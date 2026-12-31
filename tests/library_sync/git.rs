use std::time::Duration;

use serde_json::json;

use crate::{
    common::{
        ServerProcess, TempWorkspace,
        http::test_client_with_timeout,
        tracks::{append_bytes, write_track},
    },
    support::{
        assert_conflict_not_applied, assert_conflict_plan, assert_no_file_overwrite, file_size,
        git, init_remote_repo, spawn_laptop_with_sync_track,
    },
};

#[tokio::test]
async fn git_library_sync_merges_and_asks_on_conflicts() {
    let client = test_client_with_timeout(Duration::from_secs(30));

    let workspace = TempWorkspace::new("remote");
    let remote = workspace.path().join("vortexdl-library.git");
    let seed = workspace.path().join("seed");
    init_remote_repo(&remote, &seed);

    // Laptop starts with one track.
    let (laptop_music, laptop) =
        spawn_laptop_with_sync_track("laptop", &workspace, &client, Vec::new()).await;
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
    append_bytes(&laptop_track, b"laptop-edit");
    append_bytes(&desktop_track, b"desktop-edit-longer");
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
    assert_conflict_plan(&plan);

    let desktop_before = file_size(&desktop_track);
    let outcome = desktop.apply_git(&client, json!({})).await;
    assert_conflict_not_applied(&outcome);
    assert_no_file_overwrite(&desktop_track, desktop_before);

    // Resolve by taking the remote (laptop) version.
    let outcome = desktop
        .apply_git(&client, json!({ "soundcloud:101": "remote" }))
        .await;
    assert_eq!(outcome["status"], json!("applied"));
    assert_eq!(
        file_size(&desktop_track),
        file_size(&laptop_track),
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
