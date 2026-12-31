use std::{
    fs,
    path::{Path, PathBuf},
};

const MAX_LINES: usize = 250;
const EXTENSIONS: [&str; 6] = ["rs", "ts", "html", "scss", "css", "mjs"];
const IGNORED_DIRS: [&str; 7] = [
    "node_modules",
    "target",
    "dist",
    ".angular",
    "libs",
    "downloads",
    ".git",
];

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn has_checked_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| EXTENSIONS.contains(&ext))
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            let ignored = path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| IGNORED_DIRS.contains(&name));
            if !ignored {
                collect(&path, out);
            }
        } else if file_type.is_file() && has_checked_extension(&path) {
            out.push(path);
        }
    }
}

#[test]
fn all_source_files_respect_line_limit() {
    let root = repo_root();
    let mut files = Vec::new();
    // `libs/yt-audio-downloader-rs` is intentionally excluded (hard rule: never touch it).
    for rel in [
        "src",
        "tests",
        "frontend/src",
        "libs/soundcloud-rs/src",
        "libs/soundcloud-rs/tests",
    ] {
        collect(&root.join(rel), &mut files);
    }
    for rel in [
        "frontend/eslint.config.mjs",
        "frontend/eslint.local-rules.mjs",
        "frontend/eslint.spacing-rules.mjs",
    ] {
        let path = root.join(rel);
        if path.is_file() {
            files.push(path);
        }
    }
    files.sort();

    let violations: Vec<String> = files
        .into_iter()
        .filter_map(|file| {
            let content = fs::read_to_string(&file).ok()?;
            let lines = content.lines().count();
            if lines <= MAX_LINES {
                return None;
            }
            let rel = file.strip_prefix(&root).unwrap_or(&file);
            Some(format!(
                "{}: {lines} lines (max {MAX_LINES})",
                rel.display()
            ))
        })
        .collect();

    assert!(
        violations.is_empty(),
        "files exceeding {MAX_LINES}-line limit:\n{}",
        violations.join("\n")
    );
}
