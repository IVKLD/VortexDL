use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use reqwest::Client;
use serde_json::{Value, json};

use crate::common::{
    ServerProcess, TempWorkspace,
    http::{get_json, post_empty_json, post_json},
    settings::update_settings,
    tracks::write_track,
};

pub mod manifest;

pub const SYNC_TRACK_ID: i64 = 101;

impl ServerProcess {
    pub async fn configure_git(&self, client: &Client, remote_url: &Path, device_name: &str) {
        update_settings(client, self, |settings| {
            settings["librarySync"] = json!({
                "enabled": true,
                "autoSync": false,
                "remoteUrl": remote_url.to_string_lossy(),
                "branch": "main",
                "deviceName": device_name,
            });
        })
        .await;
    }

    pub async fn status(&self, client: &Client) -> Value {
        get_json(client, &self.url("/api/library-sync/status")).await
    }

    pub async fn plan_git(&self, client: &Client) -> Value {
        post_empty_json(client, &self.url("/api/library-sync/git/plan")).await
    }

    pub async fn apply_git(&self, client: &Client, resolutions: Value) -> Value {
        post_json(
            client,
            &self.url("/api/library-sync/git/apply"),
            &json!({ "resolutions": resolutions }),
        )
        .await
    }

    pub async fn plan_device(&self, client: &Client, serial: &str) -> Value {
        post_empty_json(
            client,
            &self.url(&format!("/api/devices/{serial}/sync/plan")),
        )
        .await
    }

    pub async fn apply_device(&self, client: &Client, serial: &str, resolutions: Value) -> Value {
        post_json(
            client,
            &self.url(&format!("/api/devices/{serial}/sync/apply")),
            &json!({ "resolutions": resolutions }),
        )
        .await
    }
}

pub async fn spawn_laptop_with_sync_track(
    label: &str,
    workspace: &TempWorkspace,
    client: &Client,
    envs: Vec<(String, String)>,
) -> (PathBuf, ServerProcess) {
    let laptop_music = workspace.path().join("laptop-music");
    write_track(
        &laptop_music.join("Artist - First.mp3"),
        SYNC_TRACK_ID,
        "Artist",
        "First",
        &[b'a'; 64],
    );
    let laptop = ServerProcess::spawn_with_env(label, client, laptop_music.clone(), envs).await;
    (laptop_music, laptop)
}

pub fn file_size(path: &Path) -> u64 {
    fs::metadata(path).expect("track meta").len()
}

pub fn assert_conflict_plan(plan: &Value) {
    let conflicts = plan["conflicts"].as_array().expect("conflicts array");
    assert_eq!(conflicts.len(), 1, "plan: {plan}");
    assert_eq!(conflicts[0]["key"], json!("soundcloud:101"));
    assert_eq!(conflicts[0]["reason"], json!("bothModified"));
}

pub fn assert_conflict_not_applied(outcome: &Value) {
    assert_eq!(outcome["status"], json!("conflicts"), "outcome: {outcome}");
}

pub fn assert_no_file_overwrite(path: &Path, before: u64) {
    assert_eq!(
        file_size(path),
        before,
        "unresolved conflict changed file {}",
        path.display()
    );
}

pub fn git(dir: &Path, args: &[&str]) -> String {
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

pub fn init_remote_repo(remote: &Path, seed: &Path) {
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
