#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostKey {
    pub key_type: String,
    pub key_base64: String,
}

impl HostKey {
    pub fn new(key_type: impl Into<String>, key_base64: impl Into<String>) -> Self {
        Self {
            key_type: key_type.into(),
            key_base64: key_base64.into(),
        }
    }

    /// Parses an OpenSSH public key line (`key_type base64 [comment]`).
    pub fn parse_public_line(line: &str) -> Option<Self> {
        let mut parts = line.split_whitespace();
        let key_type = parts.next()?;
        if key_type.starts_with('#') {
            return None;
        }
        let key_base64 = parts.next()?;
        Some(Self::new(key_type, key_base64))
    }
}
