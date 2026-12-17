use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const BRIDGE_ADDR: &str = "127.0.0.1:47621";
const MAX_FRAME_BYTES: usize = 1024 * 1024;

fn main() {
    let mut stdin = io::stdin().lock();
    let mut stdout = io::stdout().lock();

    let payload = match read_native_frame(&mut stdin) {
        Ok(Some(bytes)) => bytes,
        Ok(None) => return,
        Err(err) => {
            let resp = serde_json::json!({ "ok": false, "error": err }).to_string();
            let _ = write_native_frame(&mut stdout, resp.as_bytes());
            return;
        }
    };

    let body = String::from_utf8_lossy(&payload).to_string();
    let endpoint = extract_endpoint(&body);
    let minimized = endpoint != "/prepare";

    let response_json = match send_to_bridge(endpoint, &body) {
        Ok(resp) => resp,
        Err(_) => match launch_app_and_wait(endpoint, &body, minimized) {
            Ok(resp) => resp,
            Err(err) => serde_json::json!({ "ok": false, "error": err }).to_string(),
        },
    };

    let _ = write_native_frame(&mut stdout, response_json.as_bytes());
}

fn extract_endpoint(body: &str) -> &'static str {
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(body) {
        if let Some(ep) = val.get("endpoint").and_then(|v| v.as_str()) {
            return match ep.trim() {
                "/prepare" => "/prepare",
                "/probe" => "/probe",
                _ => "/enqueue",
            };
        }
    }
    "/enqueue"
}

fn read_native_frame<R: Read>(reader: &mut R) -> Result<Option<Vec<u8>>, String> {
    let mut len_buf = [0u8; 4];
    match reader.read_exact(&mut len_buf) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(format!("stdin read error: {e}")),
    }

    let len = u32::from_le_bytes(len_buf) as usize;
    if len == 0 || len > MAX_FRAME_BYTES {
        return Err(format!("invalid native message length: {len}"));
    }

    let mut buf = vec![0u8; len];
    reader
        .read_exact(&mut buf)
        .map_err(|e| format!("stdin payload error: {e}"))?;
    Ok(Some(buf))
}

fn write_native_frame<W: Write>(writer: &mut W, data: &[u8]) -> io::Result<()> {
    let len = (data.len() as u32).to_le_bytes();
    writer.write_all(&len)?;
    writer.write_all(data)?;
    writer.flush()
}

fn send_to_bridge(endpoint: &str, body: &str) -> Result<String, String> {
    let addr: SocketAddr = BRIDGE_ADDR.parse().map_err(|e| format!("{e}"))?;
    let mut stream =
        TcpStream::connect_timeout(&addr, Duration::from_millis(600)).map_err(|e| format!("{e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

    let req = format!(
        "POST {endpoint} HTTP/1.1\r\nHost: {BRIDGE_ADDR}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("bridge write error: {e}"))?;
    stream.flush().map_err(|e| format!("bridge flush error: {e}"))?;

    let mut raw = Vec::new();
    stream
        .read_to_end(&mut raw)
        .map_err(|e| format!("bridge read error: {e}"))?;

    extract_http_body(&raw)
        .ok_or_else(|| "invalid HTTP response from RustIDM bridge".to_string())
}

fn extract_http_body(raw: &[u8]) -> Option<String> {
    let pos = raw.windows(4).position(|w| w == b"\r\n\r\n")?;
    let body = &raw[pos + 4..];
    Some(String::from_utf8_lossy(body).trim().to_string())
}

fn find_app_executable() -> Option<PathBuf> {
    let exe_name = if cfg!(windows) {
        "rust-idm-app.exe"
    } else {
        "rust-idm-app"
    };

    if let Ok(current) = std::env::current_exe() {
        if let Some(dir) = current.parent() {
            let sibling = dir.join(exe_name);
            if sibling.is_file() {
                return Some(sibling);
            }
        }
    }
    None
}

fn launch_app_and_wait(endpoint: &str, body: &str, minimized: bool) -> Result<String, String> {
    let app_exe = find_app_executable()
        .ok_or_else(|| "rust-idm-app.exe not found beside rust-idm-host.exe".to_string())?;

    let mut cmd = Command::new(&app_exe);
    if minimized {
        cmd.arg("--minimized");
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x00000008;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(DETACHED_PROCESS | CREATE_NO_WINDOW);
    }

    cmd.spawn()
        .map_err(|e| format!("failed to launch {}: {e}", app_exe.display()))?;

    let addr: SocketAddr = BRIDGE_ADDR.parse().map_err(|e| format!("{e}"))?;
    let deadline = Instant::now() + Duration::from_secs(12);

    while Instant::now() < deadline {
        if TcpStream::connect_timeout(&addr, Duration::from_millis(250)).is_ok() {
            // Brief pause to allow Tauri WebView event listeners to mount before emitting prepare-download
            if endpoint == "/prepare" {
                std::thread::sleep(Duration::from_millis(450));
            }
            return send_to_bridge(endpoint, body);
        }
        std::thread::sleep(Duration::from_millis(250));
    }

    Err("timed out waiting for RustIDM bridge startup".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn test_native_frame_roundtrip() {
        let msg = br#"{"url":"https://example.com/reel/1","kind":"reel"}"#;
        let mut wire = Vec::new();
        write_native_frame(&mut wire, msg).unwrap();

        let mut cursor = Cursor::new(wire);
        let decoded = read_native_frame(&mut cursor).unwrap().unwrap();
        assert_eq!(decoded, msg);
    }

    #[test]
    fn test_extract_http_body() {
        let raw = b"HTTP/1.1 200 OK\r\nContent-Length: 11\r\n\r\n{\"ok\":true}";
        assert_eq!(extract_http_body(raw).as_deref(), Some("{\"ok\":true}"));
    }

    #[test]
    fn test_extract_endpoint() {
        assert_eq!(extract_endpoint(r#"{"endpoint":"/prepare","url":"https://x.com"}"#), "/prepare");
        assert_eq!(extract_endpoint(r#"{"endpoint":"/probe","url":"https://x.com"}"#), "/probe");
        assert_eq!(extract_endpoint(r#"{"url":"https://x.com"}"#), "/enqueue");
    }
}
