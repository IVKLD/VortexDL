use std::collections::HashSet;

use serde::Serialize;
use utoipa::ToSchema;

use crate::devices::{adb, error::DeviceError};

#[derive(Serialize, Debug, Clone, ToSchema)]
#[serde(rename_all = "camelCase")]
pub enum StorageType {
    Internal,
    SdCard,
}

#[derive(Serialize, Debug, Clone, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct StorageInfo {
    pub name: String,
    pub path: String,
    pub storage_type: StorageType,
}

const PROBE_SCRIPT: &str = r#"
for d in /storage/*; do
  [ -d "$d" ] || continue
  name=$(basename "$d")
  [ "$name" = "self" ] && continue
  if [ "$name" = "emulated" ]; then
    root="/storage/emulated/0"
  else
    root="$d"
  fi
  echo "ROOT:$name:$root"
  for entry in "$root"/*; do
    [ -d "$entry" ] || continue
    base=$(basename "$entry")
    lower=$(printf '%s' "$base" | tr 'A-Z' 'a-z')
    case "$lower" in
      music|audio) echo "SUB:$name:$entry" ;;
    esac
  done
done
"#;

fn storage_type_for_path(path: &str) -> StorageType {
    if path.contains("/storage/") && !path.contains("/emulated/") {
        StorageType::SdCard
    } else {
        StorageType::Internal
    }
}

fn process_volume(
    root_entry: Option<(String, String)>,
    subs: Vec<String>,
    seen_paths: &mut HashSet<String>,
    storages: &mut Vec<StorageInfo>,
) {
    let Some((name, root)) = root_entry else {
        return;
    };
    let storage_type = storage_type_for_path(&root);
    let is_internal = matches!(&storage_type, StorageType::Internal);

    if subs.is_empty() {
        let key = root.to_lowercase();
        if seen_paths.insert(key) {
            let label = if is_internal {
                "Internal Storage (Root)".to_string()
            } else {
                format!("SD Card ({name})")
            };
            storages.push(StorageInfo {
                name: label,
                path: root,
                storage_type,
            });
        }
        return;
    }

    for sub_path in subs {
        let key = sub_path.to_lowercase();
        if !seen_paths.insert(key) {
            continue;
        }
        let folder_name = sub_path.rsplit('/').next().unwrap_or("Music");
        let label = if is_internal {
            format!("Internal Storage ({folder_name})")
        } else {
            format!("SD Card ({name}/{folder_name})")
        };
        storages.push(StorageInfo {
            name: label,
            path: sub_path,
            storage_type: storage_type.clone(),
        });
    }
}

pub async fn get_device_storages(
    device: &str,
    custom_path: Option<&str>,
) -> Result<Vec<StorageInfo>, DeviceError> {
    let mut storages = Vec::new();

    match adb::exec_shell(device, PROBE_SCRIPT.trim()).await {
        Ok(output) => {
            let mut current_root: Option<(String, String)> = None;
            let mut found_subs = Vec::new();
            let mut seen_paths = HashSet::new();

            for line in output.lines() {
                let line = line.trim();
                if let Some(rest) = line.strip_prefix("ROOT:") {
                    process_volume(
                        current_root.take(),
                        std::mem::take(&mut found_subs),
                        &mut seen_paths,
                        &mut storages,
                    );
                    if let Some((name, root)) = rest.split_once(':') {
                        current_root = Some((name.to_string(), root.to_string()));
                    }
                } else if let Some(rest) = line.strip_prefix("SUB:")
                    && let Some((_name, sub)) = rest.split_once(':')
                {
                    found_subs.push(sub.to_string());
                }
            }
            process_volume(current_root, found_subs, &mut seen_paths, &mut storages);
        }
        Err(e) => {
            tracing::warn!("Failed to query /storage via ADB: {e}");
        }
    }

    if let Some(custom_path) = custom_path {
        let already_listed = storages
            .iter()
            .any(|s| s.path.eq_ignore_ascii_case(custom_path));
        if !already_listed && device_dir_exists(device, custom_path).await {
            storages.insert(
                0,
                StorageInfo {
                    name: format!("Configured ({custom_path})"),
                    path: custom_path.to_string(),
                    storage_type: storage_type_for_path(custom_path),
                },
            );
        }
    }

    Ok(storages)
}

pub async fn device_dir_exists(device: &str, path: &str) -> bool {
    let cmd = format!("[ -d {} ] && printf yes", adb::shell_escape(path));
    matches!(adb::exec_shell(device, &cmd).await, Ok(out) if out.trim() == "yes")
}
