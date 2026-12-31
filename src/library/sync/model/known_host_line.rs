use super::HostKey;

/// A `host-or-pattern key-type base64` line from `known_hosts` or `ssh-keyscan`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KnownHostLine {
    pub pattern: String,
    pub key: HostKey,
}

impl KnownHostLine {
    pub fn parse(line: &str) -> Option<Self> {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            return None;
        }
        let mut parts = trimmed.split_whitespace();
        let pattern = parts.next()?;
        let key_type = parts.next()?;
        let key_base64 = parts.next()?;
        Some(Self {
            pattern: pattern.to_string(),
            key: HostKey::new(key_type, key_base64),
        })
    }
}
