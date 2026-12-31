#![allow(dead_code)]
use std::{
    fs::{self, OpenOptions},
    io::Write,
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use id3::{
    Content, Tag, TagLike, Version,
    frame::{ExtendedText, Frame},
};
use reqwest::Client;
use tokio::time::sleep;

pub struct TempWorkspace {
    root: PathBuf,
}

impl TempWorkspace {
    pub fn new(prefix: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock")
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("vortexdl-{prefix}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&root).expect("create temp workspace");
        Self { root }
    }

    pub fn path(&self) -> &Path {
        &self.root
    }
}

impl Drop for TempWorkspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

pub struct ServerProcess {
    child: Child,
    port: u16,
    base_url: String,
    workspace: TempWorkspace,
    music_dir: PathBuf,
    envs: Vec<(String, String)>,
}

impl ServerProcess {
    pub async fn spawn(label: &str, client: &Client) -> Self {
        let workspace = TempWorkspace::new(label);
        let music_dir = workspace.path().join("music");
        Self::spawn_in(workspace, client, music_dir, Vec::new()).await
    }

    pub async fn spawn_with_env(
        label: &str,
        client: &Client,
        music_dir: PathBuf,
        envs: Vec<(String, String)>,
    ) -> Self {
        let workspace = TempWorkspace::new(label);
        Self::spawn_in(workspace, client, music_dir, envs).await
    }

    async fn spawn_in(
        workspace: TempWorkspace,
        client: &Client,
        music_dir: PathBuf,
        envs: Vec<(String, String)>,
    ) -> Self {
        let port = pick_free_port();
        let child = spawn_child(workspace.path(), &music_dir, &envs, port);
        let mut server = Self {
            child,
            port,
            base_url: format!("http://127.0.0.1:{port}"),
            workspace,
            music_dir,
            envs,
        };
        server.wait_ready(client).await;
        server
    }

    pub async fn restart(&mut self, client: &Client) {
        self.stop();
        self.child = spawn_child(
            self.workspace.path(),
            &self.music_dir,
            &self.envs,
            self.port,
        );
        self.wait_ready(client).await;
    }

    fn stop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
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

    pub fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base_url)
    }

    pub fn root(&self) -> &Path {
        self.workspace.path()
    }

    pub fn music_dir(&self) -> PathBuf {
        self.music_dir.clone()
    }
}

impl Drop for ServerProcess {
    fn drop(&mut self) {
        self.stop();
    }
}

fn spawn_child(workspace: &Path, music_dir: &Path, envs: &[(String, String)], port: u16) -> Child {
    let config_dir = workspace.join("config");
    let home_dir = workspace.join("home");
    fs::create_dir_all(&config_dir).expect("create config dir");
    fs::create_dir_all(&home_dir).expect("create home dir");
    fs::create_dir_all(music_dir).expect("create music dir");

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
    cmd.spawn().expect("spawn vortex-dl binary")
}

pub fn pick_free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    listener.local_addr().expect("local addr").port()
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

pub fn write_track(path: &Path, id: i64, artist: &str, title: &str, audio: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create music dir");
    }
    fs::write(path, b"").expect("create audio placeholder");
    let mut tag = Tag::new();
    tag.set_title(title);
    tag.set_artist(artist);
    set_txxx(&mut tag, "vortex-track-id", &id.to_string());
    set_txxx(&mut tag, "vortex-platform", "soundcloud");
    tag.write_to_path(path, Version::Id3v23)
        .expect("write track tags");
    let mut file = OpenOptions::new()
        .append(true)
        .open(path)
        .expect("open audio placeholder");
    file.write_all(audio).expect("append audio bytes");
}
