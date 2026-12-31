use std::{collections::HashSet, path::Path};

use crate::{
    devices::{DeviceError, adb},
    infra::FileService,
};

pub async fn ensure_dir(device: &str, dir: &str) -> Result<(), DeviceError> {
    adb::exec_shell(device, &format!("mkdir -p {}", adb::shell_escape(dir))).await?;
    Ok(())
}

pub async fn ensure_dirs(device: &str, dirs: &[String]) -> Result<(), DeviceError> {
    if dirs.is_empty() {
        return Ok(());
    }
    let escaped: Vec<String> = dirs.iter().map(|d| adb::shell_escape(d)).collect();
    adb::exec_shell(device, &format!("mkdir -p {}", escaped.join(" "))).await?;
    Ok(())
}

pub async fn list_files(device: &str, dir: &str) -> Result<HashSet<String>, DeviceError> {
    let stdout =
        adb::exec_shell(device, &format!("find {} -type f", adb::shell_escape(dir))).await?;

    let prefix = format!("{}/", dir.trim_end_matches('/'));
    Ok(stdout
        .lines()
        .filter_map(|line| {
            line.trim_end_matches(['\r', '\n'])
                .strip_prefix(&prefix)
                .map(String::from)
        })
        .collect())
}

pub async fn push(device: &str, local: &str, remote: &str) -> Result<(), DeviceError> {
    adb::exec(device, &["push", local, remote]).await?;
    Ok(())
}

pub async fn pull(device: &str, remote: &str, local: &str) -> Result<(), DeviceError> {
    adb::exec(device, &["pull", remote, local]).await?;
    Ok(())
}

/// Pulls to a temporary `.part` file and renames atomically on success so an interrupted
/// transfer never leaves a truncated audio file in the local library.
pub async fn pull_atomic(device: &str, remote: &str, local: &str) -> Result<(), DeviceError> {
    let tmp = FileService::part_path(Path::new(local));
    let tmp_str = tmp.to_string_lossy();
    if let Err(e) = pull(device, remote, tmp_str.as_ref()).await {
        let _ = FileService::remove_file_if_exists(&tmp).await;
        return Err(e);
    }
    FileService::replace_file(&tmp, Path::new(local))
        .await
        .map_err(|e| DeviceError::AdbIo {
            operation: "rename pulled file",
            source: e,
        })
}

/// Pushes to a temporary `.part` name and renames on success, so an interrupted transfer
/// never leaves a truncated file under the final name (which sync would treat as present).
pub async fn push_atomic(device: &str, local: &str, remote: &str) -> Result<(), DeviceError> {
    let tmp = FileService::part_path(Path::new(remote));
    let tmp_str = tmp.to_string_lossy();
    if let Err(e) = push(device, local, tmp_str.as_ref()).await {
        let _ = delete_file(device, tmp_str.as_ref()).await;
        return Err(e);
    }
    let cmd = format!(
        "mv -f {} {} && echo OK",
        adb::shell_escape(tmp_str.as_ref()),
        adb::shell_escape(remote)
    );
    let out = adb::exec_shell(device, &cmd).await?;
    if !out.trim_end().ends_with("OK") {
        let _ = delete_file(device, tmp_str.as_ref()).await;
        return Err(DeviceError::FinalizeFailed {
            remote: remote.to_string(),
            output: out.trim().to_string(),
        });
    }
    Ok(())
}

pub async fn delete_file(device: &str, path: &str) -> Result<(), DeviceError> {
    let cmd = format!("rm -f {}", adb::shell_escape(path));
    adb::exec_shell(device, &cmd).await?;
    Ok(())
}

pub async fn delete_dir(device: &str, path: &str) -> Result<(), DeviceError> {
    let cmd = format!("rmdir {}", adb::shell_escape(path));
    adb::exec_shell(device, &cmd).await?;
    Ok(())
}

pub async fn sync_device_fs(device: &str) -> Result<(), DeviceError> {
    adb::exec_shell(device, "sync").await?;
    Ok(())
}
