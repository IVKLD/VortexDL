use std::{
    fs::{self, OpenOptions},
    io::Write,
    time::Duration,
};

use reqwest::Client;
use serde_json::json;

use crate::{
    common::{ServerProcess, TempWorkspace, write_track},
    support::{git, init_remote_repo},
};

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
        &[b'a'; 64],
    );
    let laptop =
        ServerProcess::spawn_with_env("laptop", &client, laptop_music.clone(), Vec::new()).await;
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
    let desktop =
        ServerProcess::spawn_with_env("desktop", &client, desktop_music.clone(), Vec::new()).await;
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
        &[b'a'; 96],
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
