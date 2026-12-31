use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener as TokioTcpListener,
};

async fn read_adb_command(sock: &mut tokio::net::TcpStream) -> Option<String> {
    let mut len_buf = [0u8; 4];
    sock.read_exact(&mut len_buf).await.ok()?;
    let len_str = std::str::from_utf8(&len_buf).ok()?;
    let len = usize::from_str_radix(len_str, 16).ok()?;
    let mut payload = vec![0u8; len];
    sock.read_exact(&mut payload).await.ok()?;
    String::from_utf8(payload).ok()
}

async fn send_adb_packet(sock: &mut tokio::net::TcpStream, payload: &str) {
    let packet = format!("{:04x}{}", payload.len(), payload);
    let _ = sock.write_all(packet.as_bytes()).await;
}

async fn handle_mock_adb(mut sock: tokio::net::TcpStream, serial: String, device_root: PathBuf) {
    let Some(cmd) = read_adb_command(&mut sock).await else {
        return;
    };
    if cmd == "host:track-devices" {
        let _ = sock.write_all(b"OKAY").await;
        send_adb_packet(&mut sock, &format!("{serial}\tdevice\n")).await;
        let mut buf = [0u8; 64];
        while sock.read(&mut buf).await.unwrap_or(0) > 0 {}
        return;
    }
    if cmd == "host:devices" {
        let _ = sock.write_all(b"OKAY").await;
        send_adb_packet(&mut sock, &format!("{serial}\tdevice\n")).await;
        return;
    }
    if cmd.starts_with("host:transport:") {
        if sock.write_all(b"OKAY").await.is_err() {
            return;
        }
        let Some(shell_cmd) = read_adb_command(&mut sock).await else {
            return;
        };
        let Some(script) = shell_cmd.strip_prefix("shell:") else {
            return;
        };
        if sock.write_all(b"OKAY").await.is_err() {
            return;
        }
        let mapped = format!(
            "{}/storage",
            device_root.to_string_lossy().trim_end_matches('/')
        );
        let translated = script.replace("/storage", &mapped);
        let output = tokio::process::Command::new("sh")
            .arg("-c")
            .arg(&translated)
            .output()
            .await;
        if let Ok(output) = output {
            let mut data = output.stdout;
            data.extend_from_slice(&output.stderr);
            let _ = sock.write_all(&data).await;
        }
        let _ = sock.shutdown().await;
        return;
    }
    let _ = sock.write_all(b"FAIL").await;
}

pub async fn start_mock_adb(serial: String, device_root: PathBuf) -> u16 {
    let listener = TokioTcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind mock adb");
    let port = listener.local_addr().expect("mock adb addr").port();
    tokio::spawn(async move {
        loop {
            let Ok((sock, _)) = listener.accept().await else {
                break;
            };
            let serial = serial.clone();
            let device_root = device_root.clone();
            tokio::spawn(async move {
                handle_mock_adb(sock, serial, device_root).await;
            });
        }
    });
    port
}

pub fn write_fake_adb_cli(dir: &Path) {
    fs::create_dir_all(dir).expect("create fake adb dir");
    let script = r#"#!/bin/sh
if [ "$1" = "-s" ]; then shift 2; fi
cmd="$1"; shift
case "$cmd" in
  devices) printf 'List of devices attached\n%s\tdevice\n' "$FAKE_ADB_SERIAL" ;;
  push)
    src="$1"; dst="$2"; rel="${dst#/storage}"; real="$FAKE_ADB_ROOT/storage$rel"
    mkdir -p "$(dirname "$real")" && cp "$src" "$real" ;;
  pull)
    src="$1"; dst="$2"; rel="${src#/storage}"; real="$FAKE_ADB_ROOT/storage$rel"
    cp "$real" "$dst" ;;
  *) : ;;
esac
exit 0
"#;
    let path = dir.join("adb");
    fs::write(&path, script).expect("write fake adb");
    let mut perms = fs::metadata(&path).expect("fake adb meta").permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&path, perms).expect("chmod fake adb");
}
