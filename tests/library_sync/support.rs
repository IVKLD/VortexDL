use std::{fs, path::Path, process::Command};

use reqwest::Client;
use serde_json::{Value, json};

use crate::common::ServerProcess;

impl ServerProcess {
    pub async fn configure_git(&self, client: &Client, remote_url: &Path, device_name: &str) {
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

    pub async fn reindex(&self, client: &Client) {
        client
            .post(self.url("/api/library/reindex"))
            .send()
            .await
            .expect("POST reindex")
            .error_for_status()
            .expect("reindex status");
    }

    pub async fn status(&self, client: &Client) -> Value {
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

    pub async fn plan_git(&self, client: &Client) -> Value {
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

    pub async fn apply_git(&self, client: &Client, resolutions: Value) -> Value {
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

    pub async fn plan_device(&self, client: &Client, serial: &str) -> Value {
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

    pub async fn apply_device(&self, client: &Client, serial: &str, resolutions: Value) -> Value {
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
