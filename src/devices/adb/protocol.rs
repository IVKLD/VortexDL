use std::{collections::HashSet, env, str};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};

use crate::devices::{adb::client, error::DeviceError};

pub fn server_addr() -> String {
    let host = env::var("ADB_SERVER_HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let port = env::var("ADB_SERVER_PORT")
        .ok()
        .and_then(|p| p.parse::<u16>().ok())
        .unwrap_or(5037);
    format!("{host}:{port}")
}

pub async fn ensure_adb_server_running() -> Result<(), DeviceError> {
    let output = client::raw(&["start-server"]).await?;

    if !output.status.success() {
        return Err(DeviceError::AdbCommandFailed {
            command: "start-server".to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        });
    }
    Ok(())
}

pub async fn connect_to_adb() -> Result<TcpStream, DeviceError> {
    let addr = server_addr();
    match TcpStream::connect(&addr).await {
        Ok(s) => Ok(s),
        Err(_) => {
            ensure_adb_server_running().await?;
            TcpStream::connect(&addr)
                .await
                .map_err(|source| DeviceError::AdbConnect { addr, source })
        }
    }
}

pub async fn send_adb_cmd(stream: &mut TcpStream, cmd: &str) -> Result<(), DeviceError> {
    let payload = format!("{:04x}{}", cmd.len(), cmd);
    stream
        .write_all(payload.as_bytes())
        .await
        .map_err(|source| DeviceError::AdbIo {
            operation: "write command",
            source,
        })?;

    let mut status = [0u8; 4];
    stream
        .read_exact(&mut status)
        .await
        .map_err(|source| DeviceError::AdbIo {
            operation: "read status",
            source,
        })?;

    match &status {
        b"OKAY" => Ok(()),
        b"FAIL" => {
            let payload = read_adb_hex_packet(stream).await?;
            Err(DeviceError::AdbServerFail(
                String::from_utf8_lossy(&payload).into_owned(),
            ))
        }
        _ => Err(DeviceError::AdbUnexpectedStatus(status)),
    }
}

pub async fn read_adb_hex_packet(stream: &mut TcpStream) -> Result<Vec<u8>, DeviceError> {
    let mut len_buf = [0u8; 4];
    stream
        .read_exact(&mut len_buf)
        .await
        .map_err(|source| DeviceError::AdbIo {
            operation: "read packet length",
            source,
        })?;
    let len_str = str::from_utf8(&len_buf)?;
    let len =
        usize::from_str_radix(len_str, 16).map_err(|source| DeviceError::AdbInvalidLength {
            raw: len_str.to_string(),
            source,
        })?;

    let mut payload = vec![0u8; len];
    stream
        .read_exact(&mut payload)
        .await
        .map_err(|source| DeviceError::AdbIo {
            operation: "read packet payload",
            source,
        })?;
    Ok(payload)
}

pub async fn subscribe_track_devices() -> Result<TcpStream, DeviceError> {
    let mut stream = connect_to_adb().await?;
    send_adb_cmd(&mut stream, "host:track-devices").await?;
    Ok(stream)
}

/// Opens a shell command stream on a specific device over the direct ADB TCP socket.
pub async fn open_shell_stream(device: &str, cmd: &str) -> Result<TcpStream, DeviceError> {
    let mut stream = connect_to_adb().await?;
    let transport_cmd = format!("host:transport:{device}");
    send_adb_cmd(&mut stream, &transport_cmd).await?;
    let shell_req = format!("shell:{cmd}");
    send_adb_cmd(&mut stream, &shell_req).await?;
    Ok(stream)
}

const SHELL_EXIT_MARKER: &str = "__VORTEX_EXIT__";

/// Executes an arbitrary shell command on a specific device over the direct ADB TCP socket.
pub async fn exec_shell(device: &str, cmd: &str) -> Result<String, DeviceError> {
    let wrapped = format!(
        "{cmd}\n__vortex_status=$?\nprintf '\\n{marker}%d\\n' \"$__vortex_status\"\nexit $__vortex_status",
        marker = SHELL_EXIT_MARKER
    );
    let mut stream = open_shell_stream(device, &wrapped).await?;

    let mut response = Vec::new();
    stream
        .read_to_end(&mut response)
        .await
        .map_err(|source| DeviceError::AdbIo {
            operation: "read shell output",
            source,
        })?;

    let text = String::from_utf8_lossy(&response).into_owned();
    let Some((body, status_str)) = text.rsplit_once(SHELL_EXIT_MARKER) else {
        return Err(DeviceError::AdbCommandFailed {
            command: cmd.to_string(),
            stderr: "missing shell exit status".to_string(),
        });
    };
    let status = status_str
        .trim()
        .parse::<i32>()
        .map_err(|_| DeviceError::AdbCommandFailed {
            command: cmd.to_string(),
            stderr: format!("invalid shell exit status: {}", status_str.trim()),
        })?;
    let output = body.strip_suffix('\n').unwrap_or(body);
    if status != 0 {
        return Err(DeviceError::AdbCommandFailed {
            command: cmd.to_string(),
            stderr: output.trim().to_string(),
        });
    }
    Ok(output.to_string())
}

/// Queries currently connected devices via the ADB server socket `host:devices`.
pub async fn list_devices_tcp() -> Result<HashSet<String>, DeviceError> {
    let mut stream = connect_to_adb().await?;
    send_adb_cmd(&mut stream, "host:devices").await?;
    let payload = read_adb_hex_packet(&mut stream).await?;
    let text = String::from_utf8_lossy(&payload);
    Ok(client::parse_device_list(&text))
}

pub async fn list_devices() -> Result<HashSet<String>, DeviceError> {
    match list_devices_tcp().await {
        Ok(devices) => Ok(devices),
        Err(DeviceError::NotAvailable) => Err(DeviceError::NotAvailable),
        Err(_) => {
            let output = client::raw(&["devices"]).await?;
            let stdout = String::from_utf8_lossy(&output.stdout);
            let body = stdout.lines().skip(1).collect::<Vec<_>>().join("\n");
            Ok(client::parse_device_list(&body))
        }
    }
}

pub async fn read_device_list_update(
    stream: &mut TcpStream,
) -> Result<HashSet<String>, DeviceError> {
    let payload = read_adb_hex_packet(stream).await?;
    let payload_str = str::from_utf8(&payload)?;

    Ok(client::parse_device_list(payload_str))
}
