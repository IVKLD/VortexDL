use std::{fs, os::unix::fs::PermissionsExt};

use tokio::process::Command;
use url::Url;

use crate::{
    library::sync::{
        auth::{
            askpass_path, ensure_ssh_dir,
            key::app_key_path,
            known_hosts::{HostKey, HostTrustState, has_known_host, host_trust_state},
            known_hosts_path,
        },
        error::LibrarySyncError,
        model::{GitConnectionTestRequest, GitConnectionTestResult},
    },
    settings::LibrarySyncSettings,
};

const DEFAULT_SSH_PORT: u16 = 22;
const ASKPASS_SCRIPT: &str = include_str!("git-askpass.sh");

pub(super) enum RemoteTarget {
    Ssh { host: String, port: u16 },
    Http,
}

pub(super) fn parse_remote_location(remote_url: &str) -> Option<RemoteTarget> {
    let value = remote_url.trim();
    if value.is_empty() {
        return None;
    }

    if let Ok(url) = Url::parse(value) {
        return match url.scheme() {
            "ssh" => Some(RemoteTarget::Ssh {
                host: url.host_str()?.to_string(),
                port: url.port().unwrap_or(DEFAULT_SSH_PORT),
            }),
            "http" | "https" => Some(RemoteTarget::Http),
            _ => None,
        };
    }

    // SCP-like syntax: [user@]host:path
    let (authority, _) = value.split_once(':')?;
    if authority.is_empty() || authority.contains('/') {
        return None;
    }
    let host = authority
        .rsplit_once('@')
        .map(|(_, h)| h)
        .unwrap_or(authority)
        .trim_matches(|c| c == '[' || c == ']');
    (!host.is_empty()).then(|| RemoteTarget::Ssh {
        host: host.to_string(),
        port: DEFAULT_SSH_PORT,
    })
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn uses_app_key(mode: &str) -> bool {
    matches!(mode.to_ascii_lowercase().as_str(), "app" | "ssh-app")
}

fn ensure_askpass_script() -> Result<std::path::PathBuf, LibrarySyncError> {
    ensure_ssh_dir()?;
    let path = askpass_path();
    if fs::read_to_string(&path).ok().as_deref() != Some(ASKPASS_SCRIPT) {
        fs::write(&path, ASKPASS_SCRIPT)?;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o700));
    }
    Ok(path)
}

pub async fn git_remote_env(
    settings: &LibrarySyncSettings,
) -> Result<Vec<(String, String)>, LibrarySyncError> {
    match parse_remote_location(&settings.remote_url) {
        None => Ok(Vec::new()),
        Some(RemoteTarget::Http) => {
            let script = ensure_askpass_script()?;
            Ok(vec![
                (
                    "GIT_ASKPASS".to_string(),
                    script.to_string_lossy().into_owned(),
                ),
                ("GIT_TERMINAL_PROMPT".to_string(), "0".to_string()),
                ("GIT_CONFIG_COUNT".to_string(), "1".to_string()),
                (
                    "GIT_CONFIG_KEY_0".to_string(),
                    "credential.helper".to_string(),
                ),
                ("GIT_CONFIG_VALUE_0".to_string(), String::new()),
                ("VORTEX_GIT_USERNAME".to_string(), settings.username.clone()),
                ("VORTEX_GIT_PASSWORD".to_string(), settings.password.clone()),
            ])
        }
        Some(RemoteTarget::Ssh { host, port }) => {
            if !has_known_host(&host, port) {
                return Err(LibrarySyncError::HostKeyUnknown { host, port });
            }

            let mut parts = vec!["ssh".to_string()];
            if uses_app_key(&settings.ssh_auth_mode) {
                let key_path = app_key_path();
                if !key_path.exists() {
                    return Err(LibrarySyncError::SshKeyMissing);
                }
                parts.push("-i".to_string());
                parts.push(shell_quote(&key_path.to_string_lossy()));
                parts.push("-o".to_string());
                parts.push("IdentitiesOnly=yes".to_string());
            }

            let known_hosts = shell_quote(&format!(
                "UserKnownHostsFile={}",
                known_hosts_path().to_string_lossy()
            ));
            for option in [
                "BatchMode=yes".to_string(),
                "StrictHostKeyChecking=yes".to_string(),
                known_hosts,
                "GlobalKnownHostsFile=/dev/null".to_string(),
                "ConnectTimeout=15".to_string(),
            ] {
                parts.push("-o".to_string());
                parts.push(option);
            }

            Ok(vec![
                ("GIT_SSH_COMMAND".to_string(), parts.join(" ")),
                ("GIT_SSH_VARIANT".to_string(), "ssh".to_string()),
                ("GIT_TERMINAL_PROMPT".to_string(), "0".to_string()),
            ])
        }
    }
}

fn base_result(status: &str, message: impl Into<String>) -> GitConnectionTestResult {
    GitConnectionTestResult {
        status: status.to_string(),
        message: message.into(),
        ..Default::default()
    }
}

fn host_result(
    status: &str,
    host: &str,
    port: u16,
    key: &HostKey,
    expected: Option<String>,
) -> GitConnectionTestResult {
    let message = if status == "hostKeyRequired" {
        format!(
            "First connection to {host}:{port}. Verify the server fingerprint before trusting it."
        )
    } else {
        format!("The host key for {host}:{port} does not match the trusted fingerprint.")
    };
    GitConnectionTestResult {
        host: Some(host.to_string()),
        port: Some(port),
        key_type: Some(key.key_type.clone()),
        fingerprint: Some(key.fingerprint.clone()),
        expected_fingerprint: expected,
        ..base_result(status, message)
    }
}

async fn run_ls_remote(
    remote_url: &str,
    envs: &[(String, String)],
) -> Result<(bool, String), LibrarySyncError> {
    let mut cmd = Command::new("git");
    cmd.args(["ls-remote", remote_url])
        .env("GIT_TERMINAL_PROMPT", "0");
    for (key, value) in envs {
        cmd.env(key, value);
    }
    let output = cmd.output().await?;
    Ok((
        output.status.success(),
        String::from_utf8_lossy(&output.stderr).trim().to_string(),
    ))
}

pub async fn test_connection(
    request: &GitConnectionTestRequest,
) -> Result<GitConnectionTestResult, LibrarySyncError> {
    let settings = LibrarySyncSettings {
        remote_url: request.remote_url.trim().to_string(),
        ssh_auth_mode: request.ssh_auth_mode.clone(),
        username: request.username.clone(),
        password: request.password.clone(),
        ..Default::default()
    };
    if settings.remote_url.is_empty() {
        return Ok(base_result(
            "error",
            "Remote URL is required for testing the connection",
        ));
    }

    let Some(target) = parse_remote_location(&settings.remote_url) else {
        return Ok(base_result(
            "error",
            "Unsupported remote URL. Use ssh://, git@host:path, http:// or https://",
        ));
    };

    if let RemoteTarget::Ssh { host, port } = &target {
        match host_trust_state(host, *port).await {
            Ok(HostTrustState::Unknown(key)) => {
                return Ok(host_result("hostKeyRequired", host, *port, &key, None));
            }
            Ok(HostTrustState::Mismatch { expected, actual }) => {
                return Ok(host_result(
                    "hostKeyMismatch",
                    host,
                    *port,
                    &actual,
                    Some(expected),
                ));
            }
            Ok(HostTrustState::Trusted) => {}
            Err(e) => return Ok(base_result("error", e.to_string())),
        }
        if uses_app_key(&settings.ssh_auth_mode) && !app_key_path().exists() {
            return Ok(base_result(
                "error",
                "VortexDL SSH key has not been generated yet. Generate it below and add the public key to your Git server.",
            ));
        }
    }

    let envs = match git_remote_env(&settings).await {
        Ok(envs) => envs,
        Err(e) => return Ok(base_result("error", e.to_string())),
    };
    let (ok, stderr) = run_ls_remote(&settings.remote_url, &envs).await?;
    if ok {
        return Ok(base_result("ok", "Connection successful"));
    }
    let message = if stderr.is_empty() {
        "git ls-remote failed without an error message".to_string()
    } else {
        stderr
    };
    Ok(base_result("error", message))
}
