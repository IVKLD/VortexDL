//! Project-wide integrity guards.
//!
//! These tests do not exercise business logic in isolation. They verify that
//! independently maintained parts of the repository still agree with each other:
//! - TypeScript settings/sync models vs. Rust serde schemas,
//! - every HTTP/WebSocket path used by the frontend vs. the axum router,
//! - product rules for browser downloads vs. server-queue downloads and their icons.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(rel: &str) -> String {
    fs::read_to_string(repo_root().join(rel))
        .unwrap_or_else(|e| panic!("failed to read {rel}: {e}"))
}

fn collect_files(dir: &Path, suffix: &str, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap_or_else(|e| panic!("read_dir {}: {e}", dir.display())) {
        let entry = entry.unwrap_or_else(|e| panic!("dir entry {}: {e}", dir.display()));
        let path = entry.path();
        if path.is_dir() {
            collect_files(&path, suffix, out);
        } else if path.to_string_lossy().ends_with(suffix) {
            out.push(path);
        }
    }
}

fn snake_to_camel(name: &str) -> String {
    let mut out = String::new();
    let mut upper = false;
    for ch in name.chars() {
        if ch == '_' {
            upper = true;
            continue;
        }
        if upper {
            out.push(ch.to_ascii_uppercase());
            upper = false;
        } else {
            out.push(ch);
        }
    }
    out
}

fn variant_to_camel(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_ascii_lowercase().to_string() + chars.as_str(),
        None => String::new(),
    }
}

/// Extracts `pub struct Name { pub field: Type, ... }` bodies.
fn parse_rust_struct_fields(src: &str) -> BTreeMap<String, BTreeSet<String>> {
    let mut structs = BTreeMap::new();
    let mut rest = src;
    while let Some(start) = rest.find("pub struct ") {
        let after = &rest[start + "pub struct ".len()..];
        let name_end = after
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(after.len());
        let name = after[..name_end].to_string();
        let brace = after
            .find('{')
            .unwrap_or_else(|| panic!("struct {name} has no body"));
        let body_start = brace + 1;
        let bytes = after.as_bytes();
        let mut depth = 1usize;
        let mut i = body_start;
        while i < after.len() && depth > 0 {
            match bytes[i] {
                b'{' => depth += 1,
                b'}' => depth -= 1,
                _ => {}
            }
            i += 1;
        }
        let body = &after[body_start..i.saturating_sub(1)];
        let mut fields = BTreeSet::new();
        for line in body.lines() {
            let line = line.trim();
            if let Some(rest) = line.strip_prefix("pub ")
                && let Some((field, _ty)) = rest.split_once(':')
            {
                let field = field.trim();
                if !field.is_empty() {
                    fields.insert(snake_to_camel(field));
                }
            }
        }
        structs.insert(name, fields);
        rest = &after[i..];
    }
    structs
}

fn extract_enum_body<'a>(src: &'a str, needle: &str) -> &'a str {
    let start = src
        .find(needle)
        .unwrap_or_else(|| panic!("missing {needle}"));
    let after = &src[start + needle.len()..];
    let open = after
        .find('{')
        .unwrap_or_else(|| panic!("{needle} has no body"));
    let body_start = open + 1;
    let bytes = after.as_bytes();
    let mut depth = 1usize;
    let mut i = body_start;
    while i < after.len() && depth > 0 {
        match bytes[i] {
            b'{' => depth += 1,
            b'}' => depth -= 1,
            _ => {}
        }
        i += 1;
    }
    &after[body_start..i.saturating_sub(1)]
}

/// Extracts `export type Name = { field?: type; ... }` bodies.
fn parse_ts_types(src: &str) -> BTreeMap<String, BTreeSet<String>> {
    let mut types = BTreeMap::new();
    let mut rest = src;
    while let Some(start) = rest.find("export type ") {
        let after = &rest[start + "export type ".len()..];
        let name_end = after
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(after.len());
        let name = after[..name_end].to_string();
        let Some(eq) = after.find('=') else { break };
        let after_eq = after[eq + 1..].trim_start();
        if !after_eq.starts_with('{') {
            rest = &after[name_end..];
            continue;
        }
        let body_start = after.len() - after_eq.len() + 1;
        let close = after[body_start..]
            .find('}')
            .unwrap_or_else(|| panic!("unterminated TS type {name}"));
        let body = &after[body_start..body_start + close];
        let mut fields = BTreeSet::new();
        for line in body.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with("//") {
                continue;
            }
            let field = line.split([':', '?']).next().unwrap_or("").trim();
            if !field.is_empty() && field.chars().all(|c| c.is_alphanumeric() || c == '_') {
                fields.insert(field.to_string());
            }
        }
        types.insert(name, fields);
        rest = &after[body_start + close + 1..];
    }
    types
}

fn parse_ts_enum_values(src: &str, name: &str) -> BTreeSet<String> {
    let body = extract_enum_body(src, &format!("export enum {name}"));
    let mut values = BTreeSet::new();
    for line in body.lines() {
        if let Some((_, rhs)) = line.split_once('=') {
            let rhs = rhs.trim().trim_end_matches(',').trim();
            let val = rhs.trim_matches('\'').trim_matches('"');
            if !val.is_empty() {
                values.insert(val.to_string());
            }
        }
    }
    values
}

#[test]
fn settings_contract_matches_between_rust_and_typescript() {
    let rust = parse_rust_struct_fields(&read("src/settings/types.rs"));
    let ts = parse_ts_types(&read(
        "frontend/src/app/pages/settings-view/models/settings-form.model.ts",
    ));

    let pairs = [
        ("UserSettings", "SettingsFormModel"),
        ("SoundcloudSettings", "SoundcloudSettings"),
        ("DownloadSettings", "DownloadSettings"),
        ("SystemSettings", "SystemSettings"),
        ("NetworkSettings", "NetworkSettings"),
        ("AdbSettings", "AdbSettings"),
        ("AdbDeviceSettings", "AdbDeviceSettings"),
        ("WebDavSettings", "WebDavSettings"),
    ];

    let mut problems = Vec::new();
    for (rust_name, ts_name) in pairs {
        let rust_fields = rust
            .get(rust_name)
            .unwrap_or_else(|| panic!("missing Rust struct {rust_name}"));
        let ts_fields = ts
            .get(ts_name)
            .unwrap_or_else(|| panic!("missing TS type {ts_name}"));
        if rust_fields != ts_fields {
            let missing_in_ts: Vec<_> = rust_fields.difference(ts_fields).cloned().collect();
            let extra_in_ts: Vec<_> = ts_fields.difference(rust_fields).cloned().collect();
            problems.push(format!(
                "{rust_name} <-> {ts_name}: missing in TS {missing_in_ts:?}, extra in TS {extra_in_ts:?}"
            ));
        }
    }
    assert!(
        problems.is_empty(),
        "settings contract drift between Rust and TypeScript:\n{}",
        problems.join("\n")
    );
}

fn parse_backup_action_variants(src: &str) -> BTreeSet<String> {
    let body = extract_enum_body(src, "pub enum BackupAction");
    body.split(',')
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(variant_to_camel)
        .collect()
}

fn parse_backup_target_variants(src: &str) -> BTreeMap<String, BTreeSet<String>> {
    let body = extract_enum_body(src, "pub enum BackupTarget");
    let structs = parse_rust_struct_fields(src);
    let mut result = BTreeMap::new();

    let mut depth = 0i32;
    let mut current = String::new();
    let push_variant = |raw: &str, out: &mut BTreeMap<String, BTreeSet<String>>| {
        let raw = raw.trim();
        if raw.is_empty() {
            return;
        }
        let ident_end = raw
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(raw.len());
        let ident = &raw[..ident_end];
        let tail = raw[ident_end..].trim();
        let tag = variant_to_camel(ident);
        let mut fields = BTreeSet::new();
        if let Some(inner) = tail.strip_prefix('{') {
            let inner = inner.trim_end().trim_end_matches('}');
            for line in inner.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                if let Some((field, _ty)) = line.split_once(':') {
                    let field = field.trim();
                    if !field.is_empty() {
                        fields.insert(snake_to_camel(field));
                    }
                }
            }
        } else if let Some(inner) = tail.strip_prefix('(') {
            let ty = inner.trim_end().trim_end_matches(')').trim();
            fields = structs
                .get(ty)
                .unwrap_or_else(|| {
                    panic!("BackupTarget variant {ident} references unknown struct {ty}")
                })
                .clone();
        }
        out.insert(tag, fields);
    };

    for ch in body.chars() {
        match ch {
            '{' | '(' => {
                depth += 1;
                current.push(ch);
            }
            '}' | ')' => {
                depth -= 1;
                current.push(ch);
            }
            ',' if depth == 0 => {
                push_variant(&current, &mut result);
                current.clear();
            }
            _ => current.push(ch),
        }
    }
    push_variant(&current, &mut result);
    result
}

fn parse_ts_sync_provider_union(src: &str) -> BTreeMap<String, String> {
    let start = src
        .find("export type SyncProviderPayload")
        .expect("SyncProviderPayload type");
    let after = &src[start..];
    let end = after.find(';').expect("SyncProviderPayload terminator");
    let body = &after[..end];
    let mut result = BTreeMap::new();
    for line in body.lines() {
        let Some(open) = line.find('{') else { continue };
        let Some(close) = line.find('}') else {
            continue;
        };
        let inner = &line[open + 1..close];
        let Some((tag, ty)) = inner.split_once(':') else {
            continue;
        };
        result.insert(tag.trim().to_string(), ty.trim().to_string());
    }
    result
}

#[test]
fn backup_sync_contract_matches_between_rust_and_typescript() {
    let target_src = read("src/backup/target.rs");
    let sync_src = read("frontend/src/app/pages/settings-view/models/sync.model.ts");

    let rust_actions = parse_backup_action_variants(&target_src);
    let ts_actions = parse_ts_enum_values(&sync_src, "SyncAction");
    assert_eq!(
        rust_actions, ts_actions,
        "SyncAction values drifted between Rust BackupAction and TypeScript"
    );

    let rust_targets = parse_backup_target_variants(&target_src);
    let ts_provider_enum = parse_ts_enum_values(&sync_src, "SyncProviderType");
    let ts_union = parse_ts_sync_provider_union(&sync_src);
    let ts_types = parse_ts_types(&sync_src);

    let rust_tags: BTreeSet<String> = rust_targets.keys().cloned().collect();
    let union_tags: BTreeSet<String> = ts_union.keys().cloned().collect();
    assert_eq!(
        rust_tags, ts_provider_enum,
        "SyncProviderType enum does not match Rust BackupTarget variant tags"
    );
    assert_eq!(
        rust_tags, union_tags,
        "SyncProviderPayload union does not match Rust BackupTarget variant tags"
    );

    for (tag, rust_fields) in &rust_targets {
        let ts_type = ts_union
            .get(tag)
            .unwrap_or_else(|| panic!("missing SyncProviderPayload arm for {tag}"));
        let ts_fields = ts_types
            .get(ts_type)
            .unwrap_or_else(|| panic!("missing TS payload type {ts_type}"));
        assert_eq!(
            rust_fields, ts_fields,
            "payload fields for provider \"{tag}\" drifted between Rust ({rust_fields:?}) and TS ({ts_fields:?})"
        );
    }
}

fn extract_fn_body<'a>(src: &'a str, signature: &str) -> &'a str {
    let start = src
        .find(signature)
        .unwrap_or_else(|| panic!("missing signature {signature}"));
    let after = &src[start..];
    let open = after
        .find('{')
        .unwrap_or_else(|| panic!("no body for {signature}"));
    let bytes = after.as_bytes();
    let mut depth = 1usize;
    let mut i = open + 1;
    while i < after.len() && depth > 0 {
        match bytes[i] {
            b'{' => depth += 1,
            b'}' => depth -= 1,
            _ => {}
        }
        i += 1;
    }
    &after[open + 1..i.saturating_sub(1)]
}

/// Finds every `.<call>("literal")` argument (first argument is a string literal).
fn extract_call_string_args(src: &str, call: &str) -> Vec<String> {
    let pattern = format!(".{call}(");
    let mut out = Vec::new();
    let mut rest = src;
    while let Some(pos) = rest.find(&pattern) {
        let after = rest[pos + pattern.len()..].trim_start();
        if let Some(stripped) = after.strip_prefix('"')
            && let Some(end) = stripped.find('"')
        {
            out.push(stripped[..end].to_string());
        }
        rest = &after[after.len().min(1)..];
    }
    out
}

fn parse_nests(src: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = src;
    while let Some(pos) = rest.find(".nest(") {
        let after = rest[pos + ".nest(".len()..].trim_start();
        if let Some(stripped) = after.strip_prefix('"')
            && let Some(end) = stripped.find('"')
        {
            let prefix = stripped[..end].to_string();
            let tail = stripped[end + 1..].trim_start();
            if let Some(tail) = tail.strip_prefix(',') {
                let tail = tail.trim_start();
                let ident: String = tail
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if !ident.is_empty() {
                    out.push((prefix, ident));
                }
            }
        }
        rest = &after[after.len().min(1)..];
    }
    out
}

fn normalize_path(raw: &str) -> String {
    let raw = raw.split('?').next().unwrap_or(raw);
    let chars: Vec<char> = raw.chars().collect();
    let mut replaced = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '$' && i + 1 < chars.len() && chars[i + 1] == '{' {
            let mut depth = 1usize;
            i += 2;
            while i < chars.len() && depth > 0 {
                if chars[i] == '{' {
                    depth += 1;
                }
                if chars[i] == '}' {
                    depth -= 1;
                }
                i += 1;
            }
            replaced.push_str("{}");
        } else {
            replaced.push(chars[i]);
            i += 1;
        }
    }

    let segments: Vec<String> = replaced
        .split('/')
        .filter(|s| !s.is_empty())
        .map(|s| {
            if s == "{}" || (s.starts_with('{') && s.ends_with('}')) {
                "{}".to_string()
            } else {
                s.to_string()
            }
        })
        .collect();
    format!("/{}", segments.join("/"))
}

fn parse_backend_routes() -> BTreeSet<String> {
    let src = read("src/api/mod.rs");
    let build = extract_fn_body(&src, "pub fn build_router(");
    let mut routes = BTreeSet::new();

    for path in extract_call_string_args(build, "route") {
        routes.insert(normalize_path(&format!("/api{path}")));
    }

    for (prefix, fn_name) in parse_nests(build) {
        let fn_signature = format!("fn {fn_name}(");
        if !src.contains(&fn_signature) {
            continue;
        }
        let body = extract_fn_body(&src, &fn_signature);
        for path in extract_call_string_args(body, "route") {
            routes.insert(normalize_path(&format!("/api{prefix}{path}")));
        }
    }
    routes
}

fn extract_literal_after(call: &str) -> Option<String> {
    let call = call.trim_start();
    let quote = call.chars().next()?;
    if quote != '\'' && quote != '"' && quote != '`' {
        return None;
    }
    let end = call[1..].find(quote)?;
    Some(call[1..1 + end].to_string())
}

fn extract_http_literals(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    for method in ["get", "post", "delete", "put", "patch"] {
        let needle = format!("_http.{method}");
        let mut rest = src;
        while let Some(pos) = rest.find(&needle) {
            let after = &rest[pos + needle.len()..];
            if let Some(paren) = after.find('(')
                && let Some(lit) = extract_literal_after(&after[paren + 1..])
            {
                out.push(lit);
            }
            rest = &after[after.len().min(1)..];
        }
    }
    out
}

fn extract_socket_literals(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    for method in ["connect", "requestStream"] {
        let needle = format!(".{method}");
        let mut rest = src;
        while let Some(pos) = rest.find(&needle) {
            let after = &rest[pos + needle.len()..];
            if let Some(paren) = after.find('(')
                && let Some(lit) = extract_literal_after(&after[paren + 1..])
                && lit.starts_with('/')
            {
                out.push(lit);
            }
            rest = &after[after.len().min(1)..];
        }
    }
    out
}

fn extract_api_literals(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = src.as_bytes();
    let mut idx = 0;
    while let Some(rel) = src[idx..].find("/api/") {
        let at = idx + rel;
        let mut start = None;
        let mut i = at;
        while i > 0 {
            let c = bytes[i - 1] as char;
            if c == '`' || c == '\'' || c == '"' {
                start = Some((i - 1, c));
                break;
            }
            if c == '\n' {
                break;
            }
            i -= 1;
        }
        if let Some((qpos, quote)) = start {
            let content_start = qpos + 1;
            if let Some(end_rel) = src[content_start..].find(quote) {
                let lit = &src[content_start..content_start + end_rel];
                if lit.starts_with("/api/") {
                    out.push(lit.to_string());
                }
                idx = content_start + end_rel + 1;
                continue;
            }
        }
        idx = at + "/api/".len();
    }
    out
}

fn frontend_api_paths() -> BTreeSet<String> {
    let mut files = Vec::new();
    collect_files(&repo_root().join("frontend/src"), ".ts", &mut files);
    let mut paths = BTreeSet::new();
    for file in files {
        let name = file.to_string_lossy();
        if name.ends_with(".spec.ts") || name.ends_with("api.interceptor.ts") {
            continue;
        }
        let src =
            fs::read_to_string(&file).unwrap_or_else(|e| panic!("read {}: {e}", file.display()));
        let raw_paths = extract_http_literals(&src)
            .into_iter()
            .chain(extract_socket_literals(&src))
            .chain(extract_api_literals(&src));
        for raw in raw_paths {
            if raw.starts_with("http://") || raw.starts_with("https://") || raw.is_empty() {
                continue;
            }
            let with_prefix = if raw.starts_with("/api/") || raw == "/api" {
                raw
            } else if raw.starts_with('/') {
                format!("/api{raw}")
            } else {
                continue;
            };
            paths.insert(normalize_path(&with_prefix));
        }
    }
    paths
}

#[test]
fn frontend_http_and_websocket_calls_exist_in_backend_router() {
    let backend = parse_backend_routes();
    let frontend = frontend_api_paths();

    let missing: Vec<_> = frontend.difference(&backend).cloned().collect();
    assert!(
        missing.is_empty(),
        "frontend calls routes missing in backend router: {missing:?}\nbackend routes: {backend:?}\nfrontend paths: {frontend:?}"
    );

    for required in [
        "/api/settings",
        "/api/settings/sync",
        "/api/settings/test/soundcloud",
        "/api/settings/test/proxy/ws",
        "/api/download",
        "/api/download/direct",
        "/api/download/events",
        "/api/download/queue/{}",
        "/api/downloads",
        "/api/downloads/stats",
        "/api/search/tracks",
        "/api/stream/{}",
        "/api/devices",
        "/api/devices/ws",
        "/api/devices/{}/storage",
    ] {
        assert!(
            frontend.contains(required),
            "frontend URL extractor missed {required}; parsed: {frontend:?}"
        );
        assert!(
            backend.contains(required),
            "backend router is missing {required}; parsed: {backend:?}"
        );
    }

    // The frontend no longer triggers a full reindex on page load (startup/inotify
    // handle it), but the manual endpoint remains available on the backend.
    assert!(
        backend.contains("/api/library/reindex"),
        "backend router is missing /api/library/reindex; parsed: {backend:?}"
    );
}

fn elements_with<'a>(html: &'a str, needle: &str) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut search_from = 0;
    while let Some(rel) = html[search_from..].find(needle) {
        let pos = search_from + rel;
        let before = &html[..pos];
        let (open, close_tag) = match (before.rfind("<button"), before.rfind("<a ")) {
            (Some(b), Some(a)) if b > a => (b, "</button>"),
            (Some(_), Some(a)) => (a, "</a>"),
            (Some(b), None) => (b, "</button>"),
            (None, Some(a)) => (a, "</a>"),
            (None, None) => panic!("no <button>/<a> element before {needle}"),
        };
        let close = html[pos..]
            .find(close_tag)
            .map(|i| pos + i + close_tag.len())
            .unwrap_or_else(|| panic!("unterminated element containing {needle}"));
        out.push(&html[open..close]);
        search_from = pos + needle.len();
    }
    out
}

fn element_icon(el: &str) -> Option<String> {
    let start = el.find("<mat-icon")?;
    let after = &el[start..];
    let gt = after.find('>')?;
    let body = &after[gt + 1..];
    let end = body.find("</mat-icon>")?;
    Some(body[..end].trim().to_string())
}

#[test]
fn browser_download_controls_use_save_icon_and_queue_controls_keep_download_icon() {
    let cases = [
        (
            "frontend/src/shared/components/player/components/track-actions/track-actions.html",
            "downloadTrack.emit",
            "save",
        ),
        (
            "frontend/src/app/pages/music-tracks-view/music-tracks-view.html",
            "actions.download",
            "save",
        ),
        (
            "frontend/src/app/pages/music-tracks-view/music-detail-modal/music-detail-modal.html",
            "actions.download",
            "save",
        ),
        (
            "frontend/src/app/pages/search-view/components/search-result-item/search-result-item.html",
            "downloadTrack.emit",
            "download",
        ),
        (
            "frontend/src/app/pages/search-view/components/search-result-item/search-result-item.html",
            "downloadDirect.emit",
            "save",
        ),
        (
            "frontend/src/shared/components/bricks/header/download-dialog/download-dialog.component.html",
            "onDownloadDirect()",
            "save",
        ),
    ];

    for (file, needle, expected_icon) in cases {
        let html = read(file);
        let elements = elements_with(&html, needle);
        assert!(
            !elements.is_empty(),
            "{file}: no element found for {needle}"
        );
        for el in elements {
            let icon = element_icon(el)
                .unwrap_or_else(|| panic!("{file}: no icon in element for {needle}: {el}"));
            assert_eq!(icon, expected_icon, "{file}: wrong icon for {needle}: {el}");
        }
    }

    let dialog = read(
        "frontend/src/shared/components/bricks/header/download-dialog/download-dialog.component.html",
    );
    let queue_buttons = elements_with(&dialog, "(click)=\"onDownload()\"");
    assert_eq!(
        queue_buttons.len(),
        1,
        "expected a single server queue Download button"
    );
    assert!(
        !queue_buttons[0].contains("mat-icon"),
        "server-queue Download button must not carry a browser-download icon: {}",
        queue_buttons[0]
    );
}
