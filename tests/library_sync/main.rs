mod adb;
#[path = "../common/mod.rs"]
mod common;
mod git;
mod support;

use std::{fs, time::Duration};

use serde_json::json;

use crate::{
    adb::{start_mock_adb, write_fake_adb_cli},
    common::{
        TempWorkspace,
        http::test_client_with_timeout,
        settings::update_settings,
        tracks::{append_bytes, write_track},
    },
    support::{
        assert_conflict_not_applied, assert_conflict_plan, assert_no_file_overwrite, file_size,
        manifest::{bump_manifest_clock, read_manifest, update_manifest_entry, write_manifest},
        spawn_laptop_with_sync_track,
    },
};

#[tokio::test]
async fn adb_library_sync_uses_manifest_and_asks_on_conflicts() {
    let client = test_client_with_timeout(Duration::from_secs(30));

    let workspace = TempWorkspace::new("adb");
    let serial = "PLAYER123";
    let fake_bin = workspace.path().join("bin");
    write_fake_adb_cli(&fake_bin);
    let device_root = workspace.path().join("device");
    fs::create_dir_all(&device_root).expect("create device root");
    let adb_port = start_mock_adb(serial.to_string(), device_root.clone()).await;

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
    let (laptop_music, laptop) =
        spawn_laptop_with_sync_track("laptop-adb", &workspace, &client, envs).await;

    let remote_dir = "/storage/emulated/0/Music";
    update_settings(&client, &laptop, |settings| {
        settings["adb"] = json!({
            "autoSync": false,
            "devices": [{
                "deviceId": serial,
                "remoteMusicDir": remote_dir,
                "enabled": true,
            }],
        });
    })
    .await;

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
    let mut manifest = read_manifest(&manifest_path);
    assert!(manifest["entries"].get("soundcloud:101").is_some());

    // Device adds a track out-of-band (player is newer).
    let device_new = device_music.join("Artist/PlayerOnly.mp3");
    write_track(&device_new, 202, "Artist", "PlayerOnly", &[b'a'; 48]);
    let device_new_size = file_size(&device_new);
    let player_key = format!("adb:{serial}");
    bump_manifest_clock(&mut manifest, &player_key, 123456);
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
    write_manifest(&manifest_path, &manifest);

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
    append_bytes(&laptop_track, b"local-edit");
    append_bytes(&device_track, b"device-edit");
    laptop.reindex(&client).await;

    let mut manifest = read_manifest(&manifest_path);
    let device_size = file_size(&device_track);
    update_manifest_entry(&mut manifest, "soundcloud:101", device_size, 234567);
    bump_manifest_clock(&mut manifest, &player_key, 234567);
    write_manifest(&manifest_path, &manifest);

    let plan = laptop.plan_device(&client, serial).await;
    assert_conflict_plan(&plan);

    let local_before = file_size(&laptop_track);
    let device_before = file_size(&device_track);
    let outcome = laptop.apply_device(&client, serial, json!({})).await;
    assert_conflict_not_applied(&outcome);
    assert_no_file_overwrite(&laptop_track, local_before);
    assert_no_file_overwrite(&device_track, device_before);

    // Resolve in favor of the local version and verify device file is updated.
    let outcome = laptop
        .apply_device(&client, serial, json!({ "soundcloud:101": "local" }))
        .await;
    assert_eq!(outcome["status"], json!("applied"), "outcome: {outcome}");
    assert_eq!(
        file_size(&device_track),
        file_size(&laptop_track),
        "device file must match local resolution"
    );
}
