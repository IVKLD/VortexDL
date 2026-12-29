use std::{fs, os::unix::fs::PermissionsExt};

use tokio::process::Command;

use crate::library::sync::{
    auth::{ensure_ssh_dir, fingerprint_blob, known_hosts_path},
    error::LibrarySyncError,
};

const DEFAULT_SSH_PORT: u16 = 22;

struct KnownHost {
    key_type: String,
    key_base64: String,
}

#[derive(Clone)]
pub(super) struct HostKey {
    pub(super) key_type: String,
    pub(super) fingerprint: String,
    key_base64: String,
}

pub(super) enum HostTrustState {
    Trusted,
    Unknown(HostKey),
    Mismatch { expected: String, actual: HostKey },
}

pub(super) fn has_known_host(host: &str, port: u16) -> bool {
    find_known_host(host, port).is_some()
}

fn host_pattern(host: &str, port: u16) -> String {
    if port == DEFAULT_SSH_PORT {
        host.to_string()
    } else {
        format!("[{host}]:{port}")
    }
}

fn read_known_hosts() -> Vec<(String, KnownHost)> {
    fs::read_to_string(known_hosts_path())
        .unwrap_or_default()
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let pattern = parts.next()?;
            let key_type = parts.next()?;
            let key_base64 = parts.next()?;
            (!pattern.starts_with('#')).then(|| {
                (
                    pattern.to_string(),
                    KnownHost {
                        key_type: key_type.to_string(),
                        key_base64: key_base64.to_string(),
                    },
                )
            })
        })
        .collect()
}

fn pattern_matches(pattern: &str, host: &str, port: u16) -> bool {
    pattern == host_pattern(host, port)
        || (port == DEFAULT_SSH_PORT && pattern == format!("[{host}]:{port}"))
}

fn find_known_host(host: &str, port: u16) -> Option<KnownHost> {
    read_known_hosts()
        .into_iter()
        .find(|(pattern, _)| pattern_matches(pattern, host, port))
        .map(|(_, entry)| entry)
}

fn write_known_host(
    host: &str,
    port: u16,
    key_type: &str,
    key_base64: &str,
) -> Result<(), LibrarySyncError> {
    ensure_ssh_dir()?;
    let path = known_hosts_path();
    let mut lines: Vec<String> = fs::read_to_string(&path)
        .unwrap_or_default()
        .lines()
        .filter(|line| {
            let trimmed = line.trim();
            match trimmed.split_whitespace().next() {
                Some(pattern) if !trimmed.is_empty() && !trimmed.starts_with('#') => {
                    !pattern_matches(pattern, host, port)
                }
                _ => true,
            }
        })
        .map(str::to_string)
        .collect();
    lines.push(format!(
        "{} {key_type} {key_base64}",
        host_pattern(host, port)
    ));
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, format!("{}\n", lines.join("\n")))?;
    let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    fs::rename(&tmp, &path)?;
    Ok(())
}

fn key_rank(key_type: &str) -> u8 {
    match key_type {
        "ssh-ed25519" => 0,
        "ecdsa-sha2-nistp256" => 1,
        "ecdsa-sha2-nistp384" | "ecdsa-sha2-nistp521" => 2,
        "ssh-rsa" => 3,
        _ => 4,
    }
}

async fn scan_host_keys(host: &str, port: u16) -> Result<Vec<HostKey>, LibrarySyncError> {
    let port_string = port.to_string();
    let output = Command::new("ssh-keyscan")
        .args(["-T", "5", "-p", &port_string, host])
        .output()
        .await?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut keys: Vec<HostKey> = Vec::new();
    for line in stdout.lines() {
        let mut parts = line.split_whitespace();
        let _host = parts.next();
        let Some(key_type) = parts.next() else {
            continue;
        };
        let Some(blob) = parts.next() else {
            continue;
        };
        if keys
            .iter()
            .any(|k| k.key_type == key_type && k.key_base64 == blob)
        {
            continue;
        }
        if let Ok(fingerprint) = fingerprint_blob(blob) {
            keys.push(HostKey {
                key_type: key_type.to_string(),
                fingerprint,
                key_base64: blob.to_string(),
            });
        }
    }
    if keys.is_empty() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(LibrarySyncError::SshKeyscanFailed(if stderr.is_empty() {
            format!("no host keys returned for {host}:{port}")
        } else {
            stderr
        }));
    }
    keys.sort_by_key(|key| key_rank(&key.key_type));
    Ok(keys)
}

pub(super) async fn host_trust_state(
    host: &str,
    port: u16,
) -> Result<HostTrustState, LibrarySyncError> {
    let keys = scan_host_keys(host, port).await?;
    let actual = keys
        .first()
        .cloned()
        .ok_or_else(|| LibrarySyncError::SshKeyscanFailed("no host keys found".to_string()))?;

    let Some(entry) = find_known_host(host, port) else {
        return Ok(HostTrustState::Unknown(actual));
    };
    if keys
        .iter()
        .any(|k| k.key_type == entry.key_type && k.key_base64 == entry.key_base64)
    {
        return Ok(HostTrustState::Trusted);
    }
    let expected = fingerprint_blob(&entry.key_base64).unwrap_or_else(|_| entry.key_base64.clone());
    Ok(HostTrustState::Mismatch { expected, actual })
}

pub async fn trust_host(
    host: &str,
    port: u16,
    fingerprint: &str,
    replace: bool,
) -> Result<(), LibrarySyncError> {
    let host = host.trim();
    if host.is_empty() {
        return Err(LibrarySyncError::InvalidRemoteUrl(
            "host is required".to_string(),
        ));
    }
    let port = if port == 0 { DEFAULT_SSH_PORT } else { port };
    let keys = scan_host_keys(host, port).await?;
    let key = keys
        .iter()
        .find(|key| key.fingerprint == fingerprint.trim())
        .ok_or_else(|| LibrarySyncError::HostKeyMismatch {
            host: host.to_string(),
            port,
            expected: fingerprint.to_string(),
            actual: keys
                .first()
                .map(|k| k.fingerprint.clone())
                .unwrap_or_else(|| "unknown".to_string()),
        })?;

    if let Some(existing) = find_known_host(host, port) {
        let same = existing.key_type == key.key_type && existing.key_base64 == key.key_base64;
        if !same && !replace {
            let expected =
                fingerprint_blob(&existing.key_base64).unwrap_or_else(|_| "unknown".to_string());
            return Err(LibrarySyncError::HostKeyMismatch {
                host: host.to_string(),
                port,
                expected,
                actual: key.fingerprint.clone(),
            });
        }
    }

    write_known_host(host, port, &key.key_type, &key.key_base64)
}
