use std::{
    fs::{self, OpenOptions},
    io::Write,
    net::TcpListener,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use id3::{
    Content, Tag, TagLike, Version,
    frame::{ExtendedText, Frame},
};
use reqwest::Client;
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener as TokioTcpListener,
    time::sleep,
};

struct TempWorkspace {
    root: PathBuf,
}

impl TempWorkspace {
    fn new(prefix: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock")
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "vortexdl-libsync-{prefix}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&root).expect("create temp workspace");
        Self { root }
    }

    fn path(&self) -> &Path {
        &self.root
    }
}

impl Drop for TempWorkspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

struct ServerProcess {
    child: Child,
    base_url: String,
    _workspace: TempWorkspace,
}

impl ServerProcess {
    async fn spawn(label: &str, client: &Client, music_dir: PathBuf) -> Self {
        Self::spawn_with_env(label, client, music_dir, Vec::new()).await
    }

    async fn spawn_with_env(
        label: &str,
        client: &Client,
        music_dir: PathBuf,
        envs: Vec<(String, String)>,
    ) -> Self {
        let workspace = TempWorkspace::new(label);
        let config_dir = workspace.path().join("config");
        let home_dir = workspace.path().join("home");
        fs::create_dir_all(&config_dir).expect("create config dir");
        fs::create_dir_all(&home_dir).expect("create home dir");
        fs::create_dir_all(&music_dir).expect("create music dir");

        let port = pick_free_port();
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_vortex-dl"));
        cmd.args([
            "--serve",
            "--host",
            "127.0.0.1",
            "--port",
            &port.to_string(),
            "--output",
            music_dir.to_str().expect("utf8 music dir"),
        ])
        .env("XDG_CONFIG_HOME", &config_dir)
        .env("HOME", &home_dir)
        .stdout(Stdio::null())
        .stderr(Stdio::inherit());
        for (key, value) in envs {
            cmd.env(key, value);
        }
        let child = cmd.spawn().expect("spawn vortex-dl binary");

        let base_url = format!("http://127.0.0.1:{port}");
        let mut server = Self {
            child,
            base_url,
            _workspace: workspace,
        };
        server.wait_ready(client).await;
        server
    }

    async fn wait_ready(&mut self, client: &Client) {
        let url = format!("{}/api/settings", self.base_url);
        for _ in 0..600 {
            if let Some(status) = self.child.try_wait().expect("check child status") {
                panic!("vortex-dl exited prematurely with {status}");
            }
            if let Ok(resp) = client.get(&url).send().await
                && resp.status().is_success()
            {
                return;
            }
            sleep(Duration::from_millis(50)).await;
        }
        panic!("vortex-dl server did not become ready at {url}");
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base_url)
    }

    async fn configure_git(&self, client: &Client, remote_url: &Path, device_name: &str) {
        let mut settings: Value = client
            .get(self.url("/api/settings"))
            .send()
            .await
            .expect("GET settings")
            .error_for_status()
            .expect("settings status")
            .json()
            .await
            .expect("settings json");
        settings["librarySync"] = json!({
            "enabled": true,
            "autoSync": false,
            "remoteUrl": remote_url.to_string_lossy(),
            "branch": "main",
            "deviceName": device_name,
        });
        client
            .post(self.url("/api/settings"))
            .json(&settings)
            .send()
            .await
            .expect("POST settings")
            .error_for_status()
            .expect("settings update status");
    }

    async fn reindex(&self, client: &Client) {
        client
            .post(self.url("/api/library/reindex"))
            .send()
            .await
            .expect("POST reindex")
            .error_for_status()
            .expect("reindex status");
    }

    async fn status(&self, client: &Client) -> Value {
        client
            .get(self.url("/api/library-sync/status"))
            .send()
            .await
            .expect("GET library-sync status")
            .error_for_status()
            .expect("status HTTP")
            .json()
            .await
            .expect("status json")
    }

    async fn plan_git(&self, client: &Client) -> Value {
        client
            .post(self.url("/api/library-sync/git/plan"))
            .send()
            .await
            .expect("POST git plan")
            .error_for_status()
            .expect("plan HTTP")
            .json()
            .await
            .expect("plan json")
    }

    async fn apply_git(&self, client: &Client, resolutions: Value) -> Value {
        client
            .post(self.url("/api/library-sync/git/apply"))
            .json(&json!({ "resolutions": resolutions }))
            .send()
            .await
            .expect("POST git apply")
            .error_for_status()
            .expect("apply HTTP")
            .json()
            .await
            .expect("apply json")
    }

    async fn plan_device(&self, client: &Client, serial: &str) -> Value {
        client
            .post(self.url(&format!("/api/devices/{serial}/sync/plan")))
            .send()
            .await
            .expect("POST device sync plan")
            .error_for_status()
            .expect("device plan HTTP")
            .json()
            .await
            .expect("device plan json")
    }

    async fn apply_device(&self, client: &Client, serial: &str, resolutions: Value) -> Value {
        client
            .post(self.url(&format!("/api/devices/{serial}/sync/apply")))
            .json(&json!({ "resolutions": resolutions }))
            .send()
            .await
            .expect("POST device sync apply")
            .error_for_status()
            .expect("device apply HTTP")
            .json()
            .await
            .expect("device apply json")
    }
}

impl Drop for ServerProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn pick_free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    listener.local_addr().expect("local addr").port()
}

fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("run git");
    assert!(
        output.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn init_remote_repo(remote: &Path, seed: &Path) {
    fs::create_dir_all(remote).expect("create bare remote");
    git(remote, &["init", "--bare", "--initial-branch=main"]);
    fs::create_dir_all(seed).expect("create seed");
    git(seed, &["init", "-b", "main"]);
    fs::write(seed.join("README.md"), "vortexdl-library\n").expect("write readme");
    git(seed, &["add", "README.md"]);
    git(
        seed,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@localhost",
            "commit",
            "-m",
            "initial",
        ],
    );
    git(
        seed,
        &["push", remote.to_str().expect("remote path"), "main:main"],
    );
}

fn set_txxx(tag: &mut Tag, key: &str, value: &str) {
    tag.remove_extended_text(Some(key), None);
    tag.add_frame(Frame::with_content(
        "TXXX",
        Content::ExtendedText(ExtendedText {
            description: key.to_string(),
            value: value.to_string(),
        }),
    ));
}

fn write_track(path: &Path, id: i64, artist: &str, title: &str, extra_bytes: usize) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent");
    }
    fs::write(path, b"").expect("create audio placeholder");
    let mut tag = Tag::new();
    tag.set_title(title);
    tag.set_artist(artist);
    set_txxx(&mut tag, "vortex-track-id", &id.to_string());
    set_txxx(&mut tag, "vortex-platform", "soundcloud");
    tag.write_to_path(path, Version::Id3v23)
        .expect("write id3 tags");
    let mut file = OpenOptions::new()
        .append(true)
        .open(path)
        .expect("open audio");
    file.write_all(&vec![b'a'; extra_bytes])
        .expect("append bytes");
}

async fn read_adb_command(sock: &mut tokio::net::TcpStream) -> Option<String> {
    let mut len_buf = [0u8; 4];
    sock.read_exact(&mut len_buf).await.ok()?;
    let len_str = std::str::from_utf8(&len_buf).ok()?;
    let len = usize::from_str_radix(len_str, 16).ok()?;
    let mut payload = vec![0u8; len];
    sock.read_exact(&mut payload).await.ok()?;
    String::from_utf8(payload).ok()
}

async fn send_adb_packet(sock: &mut tokio::net::TcpStream, payload: &str) {
    let packet = format!("{:04x}{}", payload.len(), payload);
    let _ = sock.write_all(packet.as_bytes()).await;
}

async fn handle_mock_adb(mut sock: tokio::net::TcpStream, serial: String, device_root: PathBuf) {
    let Some(cmd) = read_adb_command(&mut sock).await else {
        return;
    };
    if cmd == "host:track-devices" {
        let _ = sock.write_all(b"OKAY").await;
        send_adb_packet(&mut sock, &format!("{serial}\tdevice\n")).await;
        let mut buf = [0u8; 64];
        while sock.read(&mut buf).await.unwrap_or(0) > 0 {}
        return;
    }
    if cmd == "host:devices" {
        let _ = sock.write_all(b"OKAY").await;
        send_adb_packet(&mut sock, &format!("{serial}\tdevice\n")).await;
        return;
    }
    if cmd.starts_with("host:transport:") {
        if sock.write_all(b"OKAY").await.is_err() {
            return;
        }
        let Some(shell_cmd) = read_adb_command(&mut sock).await else {
            return;
        };
        let Some(script) = shell_cmd.strip_prefix("shell:") else {
            return;
        };
        if sock.write_all(b"OKAY").await.is_err() {
            return;
        }
        let mapped = format!(
            "{}/storage",
            device_root.to_string_lossy().trim_end_matches('/')
        );
        let translated = script.replace("/storage", &mapped);
        let output = tokio::process::Command::new("sh")
            .arg("-c")
            .arg(&translated)
            .output()
            .await;
        if let Ok(output) = output {
            let mut data = output.stdout;
            data.extend_from_slice(&output.stderr);
            let _ = sock.write_all(&data).await;
        }
        let _ = sock.shutdown().await;
        return;
    }
    let _ = sock.write_all(b"FAIL").await;
}

async fn start_mock_adb(serial: String, device_root: PathBuf) -> u16 {
    let listener = TokioTcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind mock adb");
    let port = listener.local_addr().expect("mock adb addr").port();
    tokio::spawn(async move {
        loop {
            let Ok((sock, _)) = listener.accept().await else {
                break;
            };
            let serial = serial.clone();
            let device_root = device_root.clone();
            tokio::spawn(async move {
                handle_mock_adb(sock, serial, device_root).await;
            });
        }
    });
    port
}

fn write_fake_adb_cli(dir: &Path) {
    fs::create_dir_all(dir).expect("create fake adb dir");
    let script = r#"#!/bin/sh
if [ "$1" = "-s" ]; then shift 2; fi
cmd="$1"; shift
case "$cmd" in
  devices) printf 'List of devices attached\n%s\tdevice\n' "$FAKE_ADB_SERIAL" ;;
  push)
    src="$1"; dst="$2"; rel="${dst#/storage}"; real="$FAKE_ADB_ROOT/storage$rel"
    mkdir -p "$(dirname "$real")" && cp "$src" "$real" ;;
  pull)
    src="$1"; dst="$2"; rel="${src#/storage}"; real="$FAKE_ADB_ROOT/storage$rel"
    cp "$real" "$dst" ;;
  *) : ;;
esac
exit 0
"#;
    let path = dir.join("adb");
    fs::write(&path, script).expect("write fake adb");
    let mut perms = fs::metadata(&path).expect("fake adb meta").permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&path, perms).expect("chmod fake adb");
}

#[tokio::test]
async fn adb_library_sync_uses_manifest_and_asks_on_conflicts() {
    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .expect("build client");

    let workspace = TempWorkspace::new("adb");
    let serial = "PLAYER123";
    let fake_bin = workspace.path().join("bin");
    write_fake_adb_cli(&fake_bin);
    let device_root = workspace.path().join("device");
    fs::create_dir_all(&device_root).expect("create device root");
    let adb_port = start_mock_adb(serial.to_string(), device_root.clone()).await;

    let laptop_music = workspace.path().join("laptop-music");
    write_track(
        &laptop_music.join("Artist - First.mp3"),
        101,
        "Artist",
        "First",
        64,
    );

    let envs = vec![
        (
            "PATH".to_string(),
            format!(
                "{}:{}",
                fake_bin.display(),
                std::env::var("PATH").unwrap_or_default()
            ),
        ),
        (
            "FAKE_ADB_ROOT".to_string(),
            device_root.to_string_lossy().into_owned(),
        ),
        ("FAKE_ADB_SERIAL".to_string(), serial.to_string()),
        ("ADB_SERVER_HOST".to_string(), "127.0.0.1".to_string()),
        ("ADB_SERVER_PORT".to_string(), adb_port.to_string()),
    ];
    let laptop =
        ServerProcess::spawn_with_env("laptop-adb", &client, laptop_music.clone(), envs).await;

    let remote_dir = "/storage/emulated/0/Music";
    let mut settings: Value = client
        .get(laptop.url("/api/settings"))
        .send()
        .await
        .expect("GET settings")
        .error_for_status()
        .expect("settings status")
        .json()
        .await
        .expect("settings json");
    settings["adb"] = json!({
        "autoSync": false,
        "devices": [{
            "deviceId": serial,
            "remoteMusicDir": remote_dir,
            "enabled": true,
        }],
    });
    client
        .post(laptop.url("/api/settings"))
        .json(&settings)
        .send()
        .await
        .expect("POST settings")
        .error_for_status()
        .expect("settings update");

    // First sync pushes canonical layout and writes the device manifest.
    let plan = laptop.plan_device(&client, serial).await;
    assert_eq!(plan["toRemoteWrite"], json!(1), "plan: {plan}");
    assert_eq!(plan["conflicts"].as_array().expect("conflicts").len(), 0);
    let outcome = laptop.apply_device(&client, serial, json!({})).await;
    assert_eq!(outcome["status"], json!("applied"), "outcome: {outcome}");
    assert_eq!(outcome["pushed"], json!(1));

    let device_music = device_root.join("storage/emulated/0/Music");
    assert!(device_music.join("Artist/First.mp3").exists());
    let manifest_path = device_music.join(".vortex/manifest.json");
    let mut manifest: Value =
        serde_json::from_slice(&fs::read(&manifest_path).expect("read device manifest"))
            .expect("parse device manifest");
    assert!(manifest["entries"].get("soundcloud:101").is_some());

    // Device adds a track out-of-band (player is newer).
    let device_new = device_music.join("Artist/PlayerOnly.mp3");
    write_track(&device_new, 202, "Artist", "PlayerOnly", 48);
    let device_new_size = fs::metadata(&device_new)
        .expect("new device track meta")
        .len();
    let mut player_clock = manifest["clock"].as_object().cloned().unwrap_or_default();
    let player_key = format!("adb:{serial}");
    let clock_value = player_clock
        .get(&player_key)
        .and_then(Value::as_u64)
        .unwrap_or(0);
    player_clock.insert(player_key.clone(), json!(clock_value + 1));
    manifest["clock"] = Value::Object(player_clock);
    manifest["updatedAt"] = json!(123456);
    manifest["entries"]
        .as_object_mut()
        .expect("entries object")
        .insert(
            "soundcloud:202".to_string(),
            json!({
                "key": "soundcloud:202",
                "artist": "Artist",
                "title": "PlayerOnly",
                "relPath": "Artist/PlayerOnly.mp3",
                "size": device_new_size,
                "updatedAt": 123456,
            }),
        );
    fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&manifest).expect("serialize manifest"),
    )
    .expect("write device manifest");

    let plan = laptop.plan_device(&client, serial).await;
    assert_eq!(plan["toLocalWrite"], json!(1), "plan: {plan}");
    assert_eq!(plan["toRemoteWrite"], json!(0), "plan: {plan}");
    assert_eq!(plan["conflicts"].as_array().expect("conflicts").len(), 0);
    let outcome = laptop.apply_device(&client, serial, json!({})).await;
    assert_eq!(outcome["status"], json!("applied"));
    assert_eq!(outcome["pulled"], json!(1));
    assert!(laptop_music.join("Artist/PlayerOnly.mp3").exists());
    let status = laptop.status(&client).await;
    assert_eq!(status["localTracks"], json!(2), "status: {status}");

    // Both sides modify track 101: conflict must be reported, nothing overwritten.
    let laptop_track = laptop_music.join("Artist - First.mp3");
    let device_track = device_music.join("Artist/First.mp3");
    {
        let mut f = OpenOptions::new()
            .append(true)
            .open(&laptop_track)
            .expect("open laptop track");
        f.write_all(b"local-edit").expect("edit local track");
    }
    {
        let mut f = OpenOptions::new()
            .append(true)
            .open(&device_track)
            .expect("open device track");
        f.write_all(b"device-edit").expect("edit device track");
    }
    laptop.reindex(&client).await;

    let mut manifest: Value =
        serde_json::from_slice(&fs::read(&manifest_path).expect("read device manifest"))
            .expect("parse device manifest");
    let device_size = fs::metadata(&device_track)
        .expect("device track meta")
        .len();
    manifest["entries"]["soundcloud:101"]["size"] = json!(device_size);
    manifest["entries"]["soundcloud:101"]["updatedAt"] = json!(234567);
    let mut player_clock = manifest["clock"].as_object().cloned().unwrap_or_default();
    let clock_value = player_clock
        .get(&player_key)
        .and_then(Value::as_u64)
        .unwrap_or(0);
    player_clock.insert(player_key.clone(), json!(clock_value + 1));
    manifest["clock"] = Value::Object(player_clock);
    manifest["updatedAt"] = json!(234567);
    fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&manifest).expect("serialize manifest"),
    )
    .expect("write device manifest");

    let plan = laptop.plan_device(&client, serial).await;
    let conflicts = plan["conflicts"].as_array().expect("conflicts array");
    assert_eq!(conflicts.len(), 1, "plan: {plan}");
    assert_eq!(conflicts[0]["key"], json!("soundcloud:101"));
    assert_eq!(conflicts[0]["reason"], json!("bothModified"));

    let local_before = fs::metadata(&laptop_track).expect("local meta").len();
    let device_before = fs::metadata(&device_track).expect("device meta").len();
    let outcome = laptop.apply_device(&client, serial, json!({})).await;
    assert_eq!(outcome["status"], json!("conflicts"), "outcome: {outcome}");
    assert_eq!(
        fs::metadata(&laptop_track).expect("local meta").len(),
        local_before
    );
    assert_eq!(
        fs::metadata(&device_track).expect("device meta").len(),
        device_before
    );

    // Resolve in favor of the local version and verify device file is updated.
    let outcome = laptop
        .apply_device(&client, serial, json!({ "soundcloud:101": "local" }))
        .await;
    assert_eq!(outcome["status"], json!("applied"), "outcome: {outcome}");
    let local_size = fs::metadata(&laptop_track).expect("local meta").len();
    let device_size = fs::metadata(&device_track).expect("device meta").len();
    assert_eq!(
        device_size, local_size,
        "device file must match local resolution"
    );
}

#[tokio::test]
async fn git_library_sync_merges_and_asks_on_conflicts() {
    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .expect("build client");

    let workspace = TempWorkspace::new("remote");
    let remote = workspace.path().join("vortexdl-library.git");
    let seed = workspace.path().join("seed");
    init_remote_repo(&remote, &seed);

    // Laptop starts with one track.
    let laptop_music = workspace.path().join("laptop-music");
    write_track(
        &laptop_music.join("Artist - First.mp3"),
        101,
        "Artist",
        "First",
        64,
    );
    let laptop = ServerProcess::spawn("laptop", &client, laptop_music.clone()).await;
    laptop.configure_git(&client, &remote, "laptop").await;

    let status = laptop.status(&client).await;
    assert_eq!(status["localTracks"], json!(1));
    assert_eq!(status["invalidTracks"], json!(0));

    let plan = laptop.plan_git(&client).await;
    assert_eq!(plan["toRemoteWrite"], json!(1));
    assert_eq!(plan["conflicts"].as_array().expect("conflicts").len(), 0);
    let outcome = laptop.apply_git(&client, json!({})).await;
    assert_eq!(outcome["status"], json!("applied"));
    assert_eq!(outcome["pushed"], json!(1));

    // Canonical layout is stored in git.
    let remote_files = git(&remote, &["ls-tree", "-r", "--name-only", "main"]);
    assert!(
        remote_files.contains("music/Artist/First.mp3"),
        "canonical track missing in git: {remote_files}"
    );

    // Desktop starts empty and pulls the track via git.
    let desktop_music = workspace.path().join("desktop-music");
    let desktop = ServerProcess::spawn("desktop", &client, desktop_music.clone()).await;
    desktop.configure_git(&client, &remote, "desktop").await;

    let plan = desktop.plan_git(&client).await;
    assert_eq!(plan["toLocalWrite"], json!(1), "plan: {plan}");
    assert_eq!(plan["toRemoteWrite"], json!(0), "plan: {plan}");
    assert_eq!(plan["conflicts"].as_array().expect("conflicts").len(), 0);
    let outcome = desktop.apply_git(&client, json!({})).await;
    assert_eq!(outcome["status"], json!("applied"));
    assert_eq!(outcome["pulled"], json!(1));
    assert!(desktop_music.join("Artist/First.mp3").exists());

    let desktop_status = desktop.status(&client).await;
    assert_eq!(desktop_status["localTracks"], json!(1));

    // Desktop adds a second track, syncs to git; laptop pulls only that track.
    write_track(
        &desktop_music.join("flat-second.mp3"),
        202,
        "Artist",
        "Second",
        96,
    );
    desktop.reindex(&client).await;
    let plan = desktop.plan_git(&client).await;
    assert_eq!(plan["toRemoteWrite"], json!(1), "plan: {plan}");
    assert_eq!(plan["toLocalWrite"], json!(0), "plan: {plan}");
    let outcome = desktop.apply_git(&client, json!({})).await;
    assert_eq!(outcome["status"], json!("applied"));
    assert_eq!(outcome["pushed"], json!(1));

    let plan = laptop.plan_git(&client).await;
    assert_eq!(plan["toLocalWrite"], json!(1), "plan: {plan}");
    assert_eq!(plan["toRemoteWrite"], json!(0), "plan: {plan}");
    let outcome = laptop.apply_git(&client, json!({})).await;
    assert_eq!(outcome["status"], json!("applied"));
    assert_eq!(outcome["pulled"], json!(1));
    assert!(laptop_music.join("Artist/Second.mp3").exists());

    // Both sides modify the same track differently: no silent overwrite.
    // Existing local library files keep their original on-disk name; only the
    // synced representation (git + device) is canonical Artist/Title.ext.
    let laptop_track = laptop_music.join("Artist - First.mp3");
    let desktop_track = desktop_music.join("Artist/First.mp3");
    {
        let mut f = OpenOptions::new()
            .append(true)
            .open(&laptop_track)
            .expect("open laptop track");
        f.write_all(b"laptop-edit").expect("edit laptop track");
    }
    {
        let mut f = OpenOptions::new()
            .append(true)
            .open(&desktop_track)
            .expect("open desktop track");
        f.write_all(b"desktop-edit-longer")
            .expect("edit desktop track");
    }
    laptop.reindex(&client).await;
    desktop.reindex(&client).await;

    // Laptop syncs its modification to git first (no conflict: desktop still has base).
    let plan = laptop.plan_git(&client).await;
    assert_eq!(
        plan["conflicts"].as_array().expect("conflicts").len(),
        0,
        "plan: {plan}"
    );
    assert_eq!(plan["toRemoteWrite"], json!(1), "plan: {plan}");
    let outcome = laptop.apply_git(&client, json!({})).await;
    assert_eq!(outcome["status"], json!("applied"));

    // Desktop now sees a conflict and must not apply anything until resolved.
    let plan = desktop.plan_git(&client).await;
    let conflicts = plan["conflicts"].as_array().expect("conflicts array");
    assert_eq!(conflicts.len(), 1, "plan: {plan}");
    assert_eq!(conflicts[0]["key"], json!("soundcloud:101"));
    assert_eq!(conflicts[0]["reason"], json!("bothModified"));

    let desktop_before = fs::metadata(&desktop_track)
        .expect("desktop track meta")
        .len();
    let outcome = desktop.apply_git(&client, json!({})).await;
    assert_eq!(outcome["status"], json!("conflicts"));
    let desktop_after = fs::metadata(&desktop_track)
        .expect("desktop track meta")
        .len();
    assert_eq!(
        desktop_before, desktop_after,
        "unresolved conflict changed file"
    );

    // Resolve by taking the remote (laptop) version.
    let outcome = desktop
        .apply_git(&client, json!({ "soundcloud:101": "remote" }))
        .await;
    assert_eq!(outcome["status"], json!("applied"));
    let laptop_size = fs::metadata(&laptop_track)
        .expect("laptop track meta")
        .len();
    let desktop_size = fs::metadata(&desktop_track)
        .expect("desktop track meta")
        .len();
    assert_eq!(
        desktop_size, laptop_size,
        "resolved remote version must match laptop file size"
    );

    // Local device id/name and paths are exposed in status.
    let status = desktop.status(&client).await;
    assert_eq!(status["deviceName"], json!("desktop"));
    assert_eq!(status["git"]["repoInitialized"], json!(true));
    let lfs_available = std::process::Command::new("git")
        .args(["lfs", "version"])
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false);
    assert_eq!(status["git"]["lfsAvailable"], json!(lfs_available));
}
