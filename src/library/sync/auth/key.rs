use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf};

use tokio::process::Command;

use crate::library::sync::{
    auth::{ensure_ssh_dir, fingerprint_public_line, ssh_dir},
    error::LibrarySyncError,
    model::SshKeyInfoDto,
};

pub(super) fn app_key_path() -> PathBuf {
    ssh_dir().join("id_ed25519")
}

fn public_key_path() -> PathBuf {
    PathBuf::from(format!("{}.pub", app_key_path().to_string_lossy()))
}

pub fn app_key_info() -> Result<SshKeyInfoDto, LibrarySyncError> {
    let public_key = fs::read_to_string(public_key_path())
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let fingerprint = public_key
        .as_deref()
        .and_then(|line| fingerprint_public_line(line).ok());
    Ok(SshKeyInfoDto {
        exists: app_key_path().exists() && public_key.is_some(),
        public_key,
        fingerprint,
    })
}

pub async fn generate_app_key(regenerate: bool) -> Result<SshKeyInfoDto, LibrarySyncError> {
    ensure_ssh_dir()?;
    let key_path = app_key_path();
    if key_path.exists() && !regenerate {
        return app_key_info();
    }
    let _ = fs::remove_file(&key_path);
    let _ = fs::remove_file(public_key_path());

    let hostname = std::env::var("HOSTNAME")
        .or_else(|_| std::env::var("COMPUTERNAME"))
        .unwrap_or_else(|_| "vortexdl".to_string());
    let output = Command::new("ssh-keygen")
        .args([
            "-q",
            "-t",
            "ed25519",
            "-N",
            "",
            "-C",
            &format!("vortex-dl@{hostname}"),
            "-f",
        ])
        .arg(&key_path)
        .output()
        .await?;
    if !output.status.success() {
        return Err(LibrarySyncError::SshKeygenFailed(
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ));
    }
    let _ = fs::set_permissions(&key_path, fs::Permissions::from_mode(0o600));
    app_key_info()
}
