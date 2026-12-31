mod adb;
#[path = "../common/mod.rs"]
mod common;
mod git;
mod support;

use std::{
    fs::{self, OpenOptions},
    io::Write,
    time::Duration,
};

use reqwest::Client;
use serde_json::{Value, json};

use crate::{
    adb::{start_mock_adb, write_fake_adb_cli},
    common::{ServerProcess, TempWorkspace, write_track},
};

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
        &[b'a'; 64],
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
    write_track(&device_new, 202, "Artist", "PlayerOnly", &[b'a'; 48]);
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
