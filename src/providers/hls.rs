use url::Url;

use crate::providers::error::ProviderError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HlsSegment {
    pub url: String,
    pub byte_range: Option<(u64, u64)>,
    pub upstream_range: Option<(u64, u64)>,
}

#[derive(Clone, Debug)]
pub struct HlsPlaylist {
    pub segments: Vec<HlsSegment>,
    pub total_size: Option<u64>,
    pub content_type: Option<String>,
    pub duration_seconds: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ByteRange {
    Full,
    Partial(u64, u64),
    Unsatisfiable,
}

impl ByteRange {
    pub fn parse(header_str: Option<&str>, total_size: u64) -> Self {
        let Some(range_str) = header_str else {
            return Self::Full;
        };
        let Some(bytes_spec) = range_str.trim().strip_prefix("bytes=") else {
            return Self::Full;
        };
        if bytes_spec.contains(',') {
            return Self::Full;
        }
        let Some((start_str, end_str)) = bytes_spec.split_once('-') else {
            return Self::Full;
        };

        if total_size == 0 {
            return Self::Unsatisfiable;
        }

        if start_str.is_empty() {
            let Ok(suffix_len) = end_str.parse::<u64>() else {
                return Self::Unsatisfiable;
            };
            if suffix_len == 0 {
                return Self::Unsatisfiable;
            }
            let start = total_size.saturating_sub(suffix_len);
            return Self::Partial(start, total_size - 1);
        }

        let Ok(start) = start_str.parse::<u64>() else {
            return Self::Unsatisfiable;
        };
        if start >= total_size {
            return Self::Unsatisfiable;
        }

        let end = if end_str.is_empty() {
            total_size - 1
        } else {
            let Ok(parsed_end) = end_str.parse::<u64>() else {
                return Self::Unsatisfiable;
            };
            if parsed_end < start {
                return Self::Unsatisfiable;
            }
            parsed_end.min(total_size - 1)
        };

        Self::Partial(start, end)
    }
}

impl HlsPlaylist {
    pub fn is_hls_url(url: &str) -> bool {
        Url::parse(url)
            .map(|u| u.path().to_ascii_lowercase().ends_with(".m3u8"))
            .unwrap_or_else(|_| url.to_ascii_lowercase().contains(".m3u8"))
    }

    pub fn parse(manifest_text: &str, base_url: &str) -> Result<Self, ProviderError> {
        let mut raw_urls = Vec::new();
        let mut duration_sum = 0.0f64;

        for line in manifest_text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }

            if trimmed.starts_with('#') {
                if let Some((tag, value)) = Self::tag_and_value(trimmed) {
                    match (tag.as_str(), value) {
                        ("EXT-X-KEY" | "EXT-X-SESSION-KEY", attributes) => {
                            KeyAttributes::parse(attributes.unwrap_or("")).validate()?;
                        }
                        ("EXTINF", Some(rest)) => {
                            if let Some(sec) = rest
                                .split(',')
                                .next()
                                .and_then(|s| s.trim().parse::<f64>().ok())
                                .filter(|s| s.is_finite() && *s > 0.0)
                            {
                                duration_sum += sec;
                            }
                        }
                        ("EXT-X-MAP", Some(rest)) => {
                            if let Some(uri) = Self::attribute_value(rest, "URI") {
                                raw_urls.push(Self::resolve_url(base_url, &uri));
                            }
                        }
                        _ => {}
                    }
                }
                continue;
            }

            raw_urls.push(Self::resolve_url(base_url, trimmed));
        }

        if raw_urls.is_empty() {
            return Err(ProviderError::EmptyHlsPlaylist);
        }

        let raw_ranges: Vec<Option<(u64, u64)>> = raw_urls
            .iter()
            .map(|u| Self::extract_media_numbers(u))
            .collect();

        let (segments, total_size) = if raw_ranges.iter().all(Option::is_some) {
            let pairs: Vec<(u64, u64)> = raw_ranges.into_iter().map(Option::unwrap).collect();
            Self::normalize_media_ranges(&raw_urls, &pairs)
        } else {
            let segs = raw_urls
                .into_iter()
                .map(|url| HlsSegment {
                    url,
                    byte_range: None,
                    upstream_range: None,
                })
                .collect();
            (segs, None)
        };

        let duration_seconds = (duration_sum > 0.0).then_some(duration_sum);

        Ok(Self {
            segments,
            total_size,
            content_type: None,
            duration_seconds,
        })
    }

    pub fn single_nested_playlist_url(&self) -> Option<&str> {
        if self.segments.len() == 1 && Self::is_hls_url(&self.segments[0].url) {
            Some(&self.segments[0].url)
        } else {
            None
        }
    }

    pub fn segments_in_range(&self, start: u64, end: u64) -> Vec<HlsSegment> {
        self.segments
            .iter()
            .filter(|seg| seg.byte_range.is_some_and(|(s, e)| e >= start && s <= end))
            .cloned()
            .collect()
    }

    fn normalize_media_ranges(
        urls: &[String],
        pairs: &[(u64, u64)],
    ) -> (Vec<HlsSegment>, Option<u64>) {
        if pairs.is_empty() || pairs[0].0 != 0 {
            return Self::unranged_segments(urls);
        }

        let is_inclusive = pairs
            .windows(2)
            .all(|w| w[0].1 >= w[0].0 && w[1].0 == w[0].1 + 1);

        let is_exclusive = !is_inclusive
            && pairs
                .windows(2)
                .all(|w| w[0].1 > w[0].0 && w[1].0 == w[0].1);

        if is_inclusive {
            let total = pairs.last().map(|&(_, end)| end + 1);
            let segs = urls
                .iter()
                .cloned()
                .zip(pairs.iter().copied())
                .map(|(url, (start, end))| HlsSegment {
                    url,
                    byte_range: Some((start, end)),
                    upstream_range: Some((start, end)),
                })
                .collect();
            (segs, total)
        } else if is_exclusive {
            let total = pairs.last().map(|&(_, end)| end);
            let segs = urls
                .iter()
                .cloned()
                .zip(pairs.iter().copied())
                .map(|(url, (start, end))| HlsSegment {
                    url,
                    byte_range: Some((start, end - 1)),
                    upstream_range: Some((start, end - 1)),
                })
                .collect();
            (segs, total)
        } else {
            Self::unranged_segments(urls)
        }
    }

    fn unranged_segments(urls: &[String]) -> (Vec<HlsSegment>, Option<u64>) {
        let segs = urls
            .iter()
            .cloned()
            .map(|url| HlsSegment {
                url,
                byte_range: None,
                upstream_range: None,
            })
            .collect();
        (segs, None)
    }

    fn tag_and_value(line: &str) -> Option<(String, Option<&str>)> {
        let rest = line.strip_prefix('#')?;
        let (tag, value) = match rest.split_once(':') {
            Some((tag, value)) => (tag, Some(value)),
            None => (rest, None),
        };
        let tag = tag.trim().to_ascii_uppercase();
        if tag.is_empty() {
            return None;
        }
        Some((tag, value))
    }

    fn attribute_value(input: &str, attribute: &str) -> Option<String> {
        parse_attribute_list(input)
            .into_iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(attribute))
            .map(|(_, value)| value)
    }

    fn resolve_url(base_url: &str, target: &str) -> String {
        if let Ok(u) = Url::parse(target) {
            return u.to_string();
        }
        if let Ok(base) = Url::parse(base_url)
            && let Ok(joined) = base.join(target)
        {
            return joined.to_string();
        }
        target.to_string()
    }

    fn extract_media_numbers(url_str: &str) -> Option<(u64, u64)> {
        let parsed = Url::parse(url_str).ok()?;
        let parts: Vec<&str> = parsed.path().split('/').filter(|s| !s.is_empty()).collect();
        for window in parts.windows(3) {
            if window[0] == "media"
                && let (Ok(start), Ok(end)) = (window[1].parse::<u64>(), window[2].parse::<u64>())
                && end >= start
            {
                return Some((start, end));
            }
        }
        None
    }
}

#[derive(Debug, Default)]
struct KeyAttributes {
    method: Option<String>,
    keyformat: Option<String>,
    uri: Option<String>,
}

impl KeyAttributes {
    fn parse(input: &str) -> Self {
        let mut attributes = Self::default();

        for (name, value) in parse_attribute_list(input) {
            let value = value.trim();
            match name.to_ascii_uppercase().as_str() {
                "METHOD" if !value.is_empty() => {
                    attributes.method = Some(value.to_ascii_uppercase());
                }
                "KEYFORMAT" => attributes.keyformat = Some(value.to_string()),
                "URI" => attributes.uri = Some(value.to_string()),
                _ => {}
            }
        }

        attributes
    }

    fn validate(&self) -> Result<(), ProviderError> {
        let method_is_drm = self
            .method
            .as_deref()
            .is_some_and(|method| method.starts_with("SAMPLE-AES"));
        let keyformat_is_drm = self
            .keyformat
            .as_deref()
            .is_some_and(|keyformat| !keyformat.eq_ignore_ascii_case("identity"));
        let uri_is_drm = self
            .uri
            .as_deref()
            .is_some_and(|uri| uri.to_ascii_lowercase().starts_with("skd://"));

        if method_is_drm || keyformat_is_drm || uri_is_drm {
            return Err(ProviderError::DrmProtected);
        }

        if self.method.as_deref() == Some("NONE") {
            return Ok(());
        }

        let method = self
            .method
            .clone()
            .unwrap_or_else(|| "<missing>".to_string());
        Err(ProviderError::UnsupportedHlsEncryption(method))
    }
}

/// Parses an HLS attribute list. Quoted values may contain commas and spaces;
/// malformed entries are skipped without panicking.
fn parse_attribute_list(input: &str) -> Vec<(String, String)> {
    let mut attributes = Vec::new();
    let bytes = input.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        while i < bytes.len() && (bytes[i] == b',' || bytes[i].is_ascii_whitespace()) {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }

        let name_start = i;
        while i < bytes.len() && bytes[i] != b'=' && bytes[i] != b',' {
            i += 1;
        }
        let name = input[name_start..i].trim();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            while i < bytes.len() && bytes[i] != b',' {
                i += 1;
            }
            continue;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }

        let value = if i < bytes.len() && bytes[i] == b'"' {
            i += 1;
            let value_start = i;
            while i < bytes.len() && bytes[i] != b'"' {
                i += 1;
            }
            let value = input[value_start..i].to_string();
            if i < bytes.len() {
                i += 1;
            }
            while i < bytes.len() && bytes[i] != b',' {
                i += 1;
            }
            value
        } else {
            let value_start = i;
            while i < bytes.len() && bytes[i] != b',' {
                i += 1;
            }
            input[value_start..i].trim().to_string()
        };

        if !name.is_empty() {
            attributes.push((name.to_string(), value));
        }
        if i < bytes.len() && bytes[i] == b',' {
            i += 1;
        }
    }

    attributes
}

#[cfg(test)]
mod tests {
    use super::{HlsPlaylist, ProviderError, parse_attribute_list};

    const BASE_URL: &str = "https://cdn.example/track/media/0-100/playlist.m3u8";

    fn manifest_with_key(key_line: &str) -> String {
        format!(
            "#EXTM3U\n\
             #EXT-X-VERSION:7\n\
             #EXT-X-TARGETDURATION:10\n\
             #EXT-X-MAP:URI=\"init.mp4\"\n\
             {key_line}\n\
             #EXTINF:10,\n\
             segment-0.m4s\n\
             #EXT-X-ENDLIST\n"
        )
    }

    #[test]
    fn rejects_sample_aes_drm_manifest() {
        let manifest = manifest_with_key(
            "#EXT-X-KEY:METHOD=SAMPLE-AES,URI=\"skd://abc\",KEYFORMAT=\"com.apple.streamingkeydelivery\",KEYFORMATVERSIONS=\"1\"",
        );

        assert!(matches!(
            HlsPlaylist::parse(&manifest, BASE_URL),
            Err(ProviderError::DrmProtected)
        ));
    }

    #[test]
    fn rejects_sample_aes_ctr_and_cenc_manifests() {
        for method in ["SAMPLE-AES-CTR", "SAMPLE-AES-CENC"] {
            let manifest = manifest_with_key(&format!(
                "#EXT-X-KEY:METHOD={method},URI=\"data:text/plain;base64,AAAA\""
            ));
            assert!(
                matches!(
                    HlsPlaylist::parse(&manifest, BASE_URL),
                    Err(ProviderError::DrmProtected)
                ),
                "method {method} should be treated as DRM"
            );
        }
    }

    #[test]
    fn rejects_session_key_with_drm_keyformat() {
        let manifest = manifest_with_key(
            "#EXT-X-SESSION-KEY:METHOD=AES-128,URI=\"skd://abc\",KEYFORMAT=\"com.apple.streamingkeydelivery\"",
        );

        assert!(matches!(
            HlsPlaylist::parse(&manifest, BASE_URL),
            Err(ProviderError::DrmProtected)
        ));
    }

    #[test]
    fn rejects_aes_128_with_non_identity_keyformat_or_skd_uri() {
        let keyformat = manifest_with_key(
            "#EXT-X-KEY:METHOD=AES-128,URI=\"https://keys.example/key\",KEYFORMAT=\"com.widevine.alpha\"",
        );
        assert!(matches!(
            HlsPlaylist::parse(&keyformat, BASE_URL),
            Err(ProviderError::DrmProtected)
        ));

        let skd = manifest_with_key("#EXT-X-KEY:METHOD=AES-128,URI=\"skd://key-id\"");
        assert!(matches!(
            HlsPlaylist::parse(&skd, BASE_URL),
            Err(ProviderError::DrmProtected)
        ));
    }

    #[test]
    fn accepts_method_none_manifest() {
        let plain = manifest_with_key("#EXT-X-KEY:METHOD=NONE");
        let playlist = HlsPlaylist::parse(&plain, BASE_URL).expect("plain manifest");
        assert_eq!(playlist.segments.len(), 2);
        assert_eq!(
            playlist.segments[1].url,
            "https://cdn.example/track/media/0-100/segment-0.m4s"
        );
    }

    #[test]
    fn rejects_aes_128_with_identity_keyformat_as_unsupported() {
        let manifest = manifest_with_key(
            "#EXT-X-KEY:METHOD=AES-128,URI=\"https://keys.example/key\",KEYFORMAT=\"identity\"",
        );
        match HlsPlaylist::parse(&manifest, BASE_URL) {
            Err(ProviderError::UnsupportedHlsEncryption(method)) => {
                assert_eq!(method, "AES-128");
            }
            other => panic!("expected UnsupportedHlsEncryption, got {other:?}"),
        }
    }

    #[test]
    fn rejects_unknown_method_as_unsupported() {
        let manifest = manifest_with_key(
            "#EXT-X-KEY:METHOD=FOO-CIPHER,URI=\"https://keys.example/key\",KEYFORMAT=\"identity\"",
        );
        match HlsPlaylist::parse(&manifest, BASE_URL) {
            Err(ProviderError::UnsupportedHlsEncryption(method)) => {
                assert_eq!(method, "FOO-CIPHER");
            }
            other => panic!("expected UnsupportedHlsEncryption, got {other:?}"),
        }
    }

    #[test]
    fn rejects_sample_aes_method_even_with_identity_keyformat() {
        let manifest = manifest_with_key(
            "#EXT-X-KEY:METHOD=SAMPLE-AES,URI=\"https://keys.example/key\",KEYFORMAT=\"identity\"",
        );
        assert!(matches!(
            HlsPlaylist::parse(&manifest, BASE_URL),
            Err(ProviderError::DrmProtected)
        ));
    }

    #[test]
    fn rejects_key_without_method_as_unsupported() {
        for key_line in [
            "#EXT-X-KEY",
            "#EXT-X-KEY:",
            "#EXT-X-KEY:URI=\"https://keys.example/key\"",
            "#EXT-X-KEY:METHOD=\"\"",
        ] {
            let manifest = manifest_with_key(key_line);
            match HlsPlaylist::parse(&manifest, BASE_URL) {
                Err(ProviderError::UnsupportedHlsEncryption(method)) => {
                    assert_eq!(method, "<missing>", "key line: {key_line}");
                }
                other => panic!("expected UnsupportedHlsEncryption for {key_line}, got {other:?}"),
            }
        }
    }

    #[test]
    fn parses_quoted_commas_and_spaces_in_attributes() {
        let attributes = parse_attribute_list(
            r#"METHOD=AES-128, URI="https://keys.example/key?a=1,2", KEYFORMAT = "identity""#,
        );
        assert_eq!(
            attributes,
            vec![
                ("METHOD".to_string(), "AES-128".to_string()),
                (
                    "URI".to_string(),
                    "https://keys.example/key?a=1,2".to_string()
                ),
                ("KEYFORMAT".to_string(), "identity".to_string()),
            ]
        );

        let manifest = manifest_with_key(
            "#EXT-X-KEY:METHOD=AES-128, URI=\"https://keys.example/key?a=1,2\", KEYFORMAT = \"identity\"",
        );
        match HlsPlaylist::parse(&manifest, BASE_URL) {
            Err(ProviderError::UnsupportedHlsEncryption(method)) => {
                assert_eq!(method, "AES-128");
            }
            other => panic!("expected UnsupportedHlsEncryption, got {other:?}"),
        }
    }

    #[test]
    fn rejects_manifest_with_any_unsupported_key_line() {
        let manifest = "#EXTM3U\n\
                        #EXT-X-KEY:METHOD=NONE\n\
                        #EXT-X-KEY:METHOD=AES-128,URI=\"https://keys.example/key\",KEYFORMAT=\"identity\"\n\
                        #EXTINF:10,\n\
                        segment-0.m4s\n";
        match HlsPlaylist::parse(manifest, BASE_URL) {
            Err(ProviderError::UnsupportedHlsEncryption(method)) => {
                assert_eq!(method, "AES-128");
            }
            other => panic!("expected UnsupportedHlsEncryption, got {other:?}"),
        }
    }

    #[test]
    fn rejects_session_key_encryption_in_master_playlist() {
        let master = "#EXTM3U\n\
                      #EXT-X-SESSION-KEY:METHOD=AES-128,URI=\"https://keys.example/key\",KEYFORMAT=\"identity\"\n\
                      #EXT-X-STREAM-INF:BANDWIDTH=128000\n\
                      media.m3u8\n";
        match HlsPlaylist::parse(master, BASE_URL) {
            Err(ProviderError::UnsupportedHlsEncryption(method)) => {
                assert_eq!(method, "AES-128");
            }
            other => panic!("expected UnsupportedHlsEncryption, got {other:?}"),
        }

        let drm_master = "#EXTM3U\n\
                          #EXT-X-SESSION-KEY:METHOD=SAMPLE-AES-CTR,URI=\"skd://key\"\n\
                          #EXT-X-STREAM-INF:BANDWIDTH=128000\n\
                          media.m3u8\n";
        assert!(matches!(
            HlsPlaylist::parse(drm_master, BASE_URL),
            Err(ProviderError::DrmProtected)
        ));
    }

    #[test]
    fn normalizes_tag_case() {
        let manifest =
            manifest_with_key("#ext-x-key:method=aes-128,uri=\"https://keys.example/key\"");
        match HlsPlaylist::parse(&manifest, BASE_URL) {
            Err(ProviderError::UnsupportedHlsEncryption(method)) => {
                assert_eq!(method, "AES-128");
            }
            other => panic!("expected UnsupportedHlsEncryption, got {other:?}"),
        }
    }

    #[test]
    fn parses_manifest_without_key() {
        let manifest = "#EXTM3U\n\
                        #EXTINF:5.0,\n\
                        https://cdn.example/seg0.m4s\n\
                        #EXTINF:5.0,\n\
                        https://cdn.example/seg1.m4s\n";
        let playlist = HlsPlaylist::parse(manifest, BASE_URL).expect("manifest");
        assert_eq!(playlist.segments.len(), 2);
        assert_eq!(playlist.duration_seconds, Some(10.0));
    }
}
