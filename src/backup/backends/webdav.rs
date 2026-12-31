use base64::{Engine as _, engine::general_purpose::STANDARD};
use reqwest::{
    Client, Method, StatusCode,
    header::{AUTHORIZATION, CONTENT_TYPE},
};
use tracing::debug;
use url::Url;

use super::REQUEST_TIMEOUT;
use crate::backup::{WebDavBackupConfig, error::BackupError};

const SNAPSHOT_FILENAME: &str = "state.json";

pub struct WebDavBackend {
    client: Client,
    dir_urls: Vec<String>,
    file_url: String,
    auth_header: String,
}

impl WebDavBackend {
    pub fn new(
        base_url: impl AsRef<str>,
        remote_dir: impl AsRef<str>,
        username: impl AsRef<str>,
        password: impl AsRef<str>,
    ) -> Result<Self, BackupError> {
        let client = Client::builder().timeout(REQUEST_TIMEOUT).build()?;

        let credentials = format!("{}:{}", username.as_ref(), password.as_ref());
        let auth_header = format!("Basic {}", STANDARD.encode(credentials.as_bytes()));

        let root = parse_root(base_url.as_ref())?;
        let dir_segments = parse_dir_segments(remote_dir.as_ref())?;
        let mut current = root.clone();
        let mut dir_urls = Vec::with_capacity(dir_segments.len());

        for segment in dir_segments {
            current = append_segment(&current, &segment, true)?;
            ensure_within_root(&root, &current)?;
            dir_urls.push(current.as_str().to_string());
        }

        let file_url = append_segment(&current, SNAPSHOT_FILENAME, false)?;
        ensure_within_root(&root, &file_url)?;

        Ok(Self {
            client,
            dir_urls,
            file_url: file_url.into(),
            auth_header,
        })
    }

    pub fn from_config(config: &WebDavBackupConfig) -> Result<Self, BackupError> {
        Self::new(
            config.base_url.as_str(),
            config.remote_dir.to_string_lossy(),
            &config.username,
            &config.password,
        )
    }

    async fn ensure_dir(&self) -> Result<(), BackupError> {
        for dir_url in &self.dir_urls {
            let response = self
                .client
                .request(Method::from_bytes(b"MKCOL").unwrap(), dir_url)
                .header(AUTHORIZATION, &self.auth_header)
                .send()
                .await?;

            match response.status() {
                s if s.is_success() => {}
                StatusCode::METHOD_NOT_ALLOWED => {}
                other => return Err(BackupError::from_status(other)),
            }
        }
        Ok(())
    }

    pub async fn upload(&self, data: Vec<u8>) -> Result<(), BackupError> {
        debug!("WebDAV upload to {}", self.file_url);

        self.ensure_dir().await?;

        let response = self
            .client
            .put(&self.file_url)
            .header(AUTHORIZATION, &self.auth_header)
            .header(CONTENT_TYPE, "application/json")
            .body(data)
            .send()
            .await?;

        match response.status() {
            s if s.is_success() => {
                debug!("WebDAV upload complete");
                Ok(())
            }
            other => Err(BackupError::from_status(other)),
        }
    }

    pub async fn download(&self) -> Result<Vec<u8>, BackupError> {
        debug!("WebDAV download from {}", self.file_url);

        let response = self
            .client
            .get(&self.file_url)
            .header(AUTHORIZATION, &self.auth_header)
            .send()
            .await?;

        match response.status() {
            s if s.is_success() => {
                let bytes = response.bytes().await?;
                debug!("WebDAV download complete ({} bytes)", bytes.len());
                Ok(bytes.to_vec())
            }
            other => Err(BackupError::from_status(other)),
        }
    }
}

fn parse_root(raw: &str) -> Result<Url, BackupError> {
    let mut url =
        Url::parse(raw).map_err(|err| BackupError::InvalidUrl(format!("{raw}: {err}")))?;
    if url.cannot_be_a_base() || !matches!(url.scheme(), "http" | "https") {
        return Err(BackupError::InvalidUrl(raw.to_string()));
    }
    url.set_query(None);
    url.set_fragment(None);
    if !url.path().ends_with('/') {
        url.path_segments_mut()
            .map_err(|_| BackupError::InvalidUrl(raw.to_string()))?
            .push("");
    }
    Ok(url)
}

fn parse_dir_segments(raw: &str) -> Result<Vec<String>, BackupError> {
    if raw.starts_with('/') || raw.starts_with('\\') || raw.contains('\0') {
        return Err(BackupError::PathTraversal);
    }

    let mut segments = Vec::new();
    for segment in raw.split(['/', '\\']) {
        if segment.is_empty() {
            continue;
        }
        if segment == "." || segment == ".." || segment.contains(':') {
            return Err(BackupError::PathTraversal);
        }
        segments.push(segment.to_string());
    }
    Ok(segments)
}

fn append_segment(base: &Url, segment: &str, trailing_slash: bool) -> Result<Url, BackupError> {
    let mut next = base.clone();
    {
        let mut segments = next
            .path_segments_mut()
            .map_err(|_| BackupError::InvalidUrl(base.to_string()))?;
        segments.pop_if_empty().push(segment);
        if trailing_slash {
            segments.push("");
        }
    }
    Ok(next)
}

fn ensure_within_root(root: &Url, candidate: &Url) -> Result<(), BackupError> {
    if !candidate.as_str().starts_with(root.as_str())
        || candidate
            .path()
            .split('/')
            .any(|part| part == "." || part == "..")
    {
        return Err(BackupError::PathTraversal);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_path_traversal_and_absolute_remote_dirs() {
        for remote_dir in [
            "../escape",
            "a/../../escape",
            "/absolute",
            "\\absolute",
            "a/./b",
            "C:\\escape",
        ] {
            assert!(
                matches!(
                    WebDavBackend::new("https://example.com/dav", remote_dir, "user", "pass"),
                    Err(BackupError::PathTraversal)
                ),
                "expected traversal rejection for {remote_dir}"
            );
        }
    }

    #[test]
    fn builds_nested_directory_and_file_urls() {
        let backend = WebDavBackend::new(
            "https://example.com/dav",
            "backups/vortexdl",
            "user",
            "pass",
        )
        .expect("backend");

        assert_eq!(
            backend.dir_urls,
            vec![
                "https://example.com/dav/backups/".to_string(),
                "https://example.com/dav/backups/vortexdl/".to_string(),
            ]
        );
        assert_eq!(
            backend.file_url,
            "https://example.com/dav/backups/vortexdl/state.json"
        );
    }
}
