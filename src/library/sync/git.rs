use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
};

use tokio::process::Command;

use crate::{
    infra::APP_DIR,
    library::sync::{error::LibrarySyncError, model::LibraryManifest},
    settings::LibrarySyncSettings,
};

const LFS_ATTRIBUTES: &[&str] = &[
    "*.mp3 filter=lfs diff=lfs merge=lfs -text",
    "*.flac filter=lfs diff=lfs merge=lfs -text",
    "*.wav filter=lfs diff=lfs merge=lfs -text",
    "*.m4a filter=lfs diff=lfs merge=lfs -text",
    "*.aac filter=lfs diff=lfs merge=lfs -text",
    "*.ogg filter=lfs diff=lfs merge=lfs -text",
    "*.opus filter=lfs diff=lfs merge=lfs -text",
    "*.wma filter=lfs diff=lfs merge=lfs -text",
    "*.alac filter=lfs diff=lfs merge=lfs -text",
    "*.aiff filter=lfs diff=lfs merge=lfs -text",
    "*.aif filter=lfs diff=lfs merge=lfs -text",
];

pub fn repo_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(APP_DIR)
        .join("library-repo")
}

pub fn lfs_available() -> bool {
    static LFS: OnceLock<bool> = OnceLock::new();
    *LFS.get_or_init(|| {
        std::process::Command::new("git")
            .args(["lfs", "version"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    })
}

async fn git_capture(
    repo: &Path,
    args: &[&str],
) -> Result<(bool, String, String), LibrarySyncError> {
    git_capture_with_env(Some(repo), args, &[]).await
}

async fn git_capture_with_env(
    repo: Option<&Path>,
    args: &[&str],
    envs: &[(String, String)],
) -> Result<(bool, String, String), LibrarySyncError> {
    let mut cmd = Command::new("git");
    if let Some(repo) = repo {
        cmd.arg("-C").arg(repo);
    }
    cmd.args(args).env("GIT_TERMINAL_PROMPT", "0");
    for (key, value) in envs {
        cmd.env(key, value);
    }
    let output = cmd.output().await.map_err(LibrarySyncError::Io)?;
    let ok = output.status.success();
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    Ok((ok, stdout, stderr))
}

pub async fn git(repo: &Path, args: &[&str]) -> Result<String, LibrarySyncError> {
    let (ok, stdout, stderr) = git_capture(repo, args).await?;
    if !ok {
        return Err(LibrarySyncError::GitCommand {
            args: args.join(" "),
            stderr: stderr.trim().to_string(),
        });
    }
    Ok(stdout)
}

async fn git_status(repo: &Path, args: &[&str]) -> Result<bool, LibrarySyncError> {
    let (ok, _stdout, _stderr) = git_capture(repo, args).await?;
    Ok(ok)
}

/// Initializes (or updates) the local mirror repo and fetches the remote branch.
/// Returns whether the remote branch exists.
pub async fn ensure_fetched(
    remote_url: &str,
    branch: &str,
    auth: &LibrarySyncSettings,
) -> Result<bool, LibrarySyncError> {
    let repo = repo_dir();
    if !repo.join(".git").exists() {
        std::fs::create_dir_all(&repo)?;
        git(&repo, &["init", "-b", branch]).await?;
        git(&repo, &["remote", "add", "origin", remote_url]).await?;
    } else {
        // Keep remote URL in sync with settings.
        if git_status(&repo, &["remote", "get-url", "origin"]).await? {
            let _ = git(&repo, &["remote", "set-url", "origin", remote_url]).await;
        } else {
            git(&repo, &["remote", "add", "origin", remote_url]).await?;
        }
    }

    let _ = git(&repo, &["config", "user.name", "VortexDL"]).await;
    let _ = git(&repo, &["config", "user.email", "vortexdl@localhost"]).await;

    let envs = crate::library::sync::auth::git_remote_env(auth).await?;
    let (ok, _stdout, stderr) = git_capture_with_env(
        Some(&repo),
        &[
            "fetch",
            "origin",
            &format!("+refs/heads/{branch}:refs/remotes/origin/{branch}"),
        ],
        &envs,
    )
    .await?;
    let has_remote = if ok {
        git_status(
            &repo,
            &["rev-parse", "--verify", &format!("origin/{branch}")],
        )
        .await?
    } else if stderr.contains("couldn't find remote ref") || stderr.contains("No such remote ref") {
        false
    } else {
        return Err(LibrarySyncError::GitCommand {
            args: format!("fetch origin {branch}"),
            stderr: stderr.trim().to_string(),
        });
    };

    Ok(has_remote)
}

pub async fn read_remote_manifests(branch: &str) -> Result<Vec<LibraryManifest>, LibrarySyncError> {
    let repo = repo_dir();
    let rev = format!("origin/{branch}");
    let (ok, stdout, _stderr) = git_capture(
        &repo,
        &["ls-tree", "-r", "--name-only", &rev, ".vortex/devices"],
    )
    .await?;
    if !ok {
        return Ok(Vec::new());
    }
    let mut manifests = Vec::new();
    for path in stdout.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let spec = format!("{rev}:{path}");
        let (ok, json, _stderr) = git_capture(&repo, &["show", &spec]).await?;
        if !ok {
            continue;
        }
        match serde_json::from_str::<LibraryManifest>(&json) {
            Ok(manifest) => manifests.push(manifest),
            Err(e) => {
                tracing::warn!("Ignoring invalid remote manifest {path}: {e}");
            }
        }
    }
    Ok(manifests)
}

/// Checks out the remote branch into the working tree (used only when applying changes).
pub async fn checkout_remote(branch: &str, has_remote: bool) -> Result<(), LibrarySyncError> {
    let repo = repo_dir();
    if has_remote {
        git(
            &repo,
            &["checkout", "-f", "-B", branch, &format!("origin/{branch}")],
        )
        .await?;
        let _ = git(&repo, &["clean", "-fd"]).await;
    } else {
        // Empty remote repository: ensure we are on the expected unborn branch.
        let _ = git(
            &repo,
            &["symbolic-ref", "HEAD", &format!("refs/heads/{branch}")],
        )
        .await;
    }
    Ok(())
}

pub async fn ensure_lfs_setup() -> Result<(), LibrarySyncError> {
    if !lfs_available() {
        return Ok(());
    }
    let repo = repo_dir();
    let _ = git(&repo, &["lfs", "install", "--local"]).await;
    let attrs_path = repo.join(".gitattributes");
    let existing = std::fs::read_to_string(&attrs_path).unwrap_or_default();
    let mut append = String::new();
    for line in LFS_ATTRIBUTES {
        if !existing.lines().any(|l| l.trim() == *line) {
            append.push_str(line);
            append.push('\n');
        }
    }
    if !append.is_empty() {
        let mut content = existing;
        if !content.is_empty() && !content.ends_with('\n') {
            content.push('\n');
        }
        content.push_str(&append);
        std::fs::write(&attrs_path, content)?;
    }
    Ok(())
}

pub async fn path_exists(relative: &str) -> bool {
    let repo = repo_dir();
    repo.join(relative).exists()
}

pub async fn commit_and_push(
    branch: &str,
    message: &str,
    auth: &LibrarySyncSettings,
) -> Result<bool, LibrarySyncError> {
    let repo = repo_dir();
    git(&repo, &["add", "-A"]).await?;
    let has_staged = !git_status(&repo, &["diff", "--cached", "--quiet"]).await?;
    if !has_staged {
        return Ok(false);
    }
    git(&repo, &["commit", "-m", message]).await?;

    let envs = crate::library::sync::auth::git_remote_env(auth).await?;
    for attempt in 0..3 {
        let push = git_capture_with_env(
            Some(&repo),
            &["push", "origin", &format!("HEAD:{branch}")],
            &envs,
        )
        .await?;
        if push.0 {
            return Ok(true);
        }
        if attempt == 2 {
            return Err(LibrarySyncError::GitCommand {
                args: format!("push origin HEAD:{branch}"),
                stderr: push.2.trim().to_string(),
            });
        }
        let pull =
            git_capture_with_env(Some(&repo), &["pull", "--rebase", "origin", branch], &envs)
                .await?;
        if !pull.0 {
            let _ = git_capture(&repo, &["rebase", "--abort"]).await;
            return Err(LibrarySyncError::GitCommand {
                args: format!("pull --rebase origin {branch}"),
                stderr: pull.2.trim().to_string(),
            });
        }
    }
    Ok(true)
}
