use crate::device;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::{Command, Stdio};

/// Start a local HTTP server on port 9081 that proxies video recordings
/// from Dahua devices via ffmpeg (handles digest auth).
/// Endpoint: GET /playback?device_id=X&file_path=Y
pub fn start_server() {
    std::thread::spawn(|| {
        let listener = match TcpListener::bind("127.0.0.1:9081") {
            Ok(l) => l,
            Err(e) => {
                eprintln!("Playback server failed to bind: {}", e);
                return;
            }
        };
        println!("Playback server listening on http://127.0.0.1:9081");

        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || {
                handle_request(stream);
            });
        }
    });
}

fn handle_request(mut tcp: std::net::TcpStream) {
    let mut buf = [0u8; 4096];
    let n = match tcp.read(&mut buf) {
        Ok(n) if n > 0 => n,
        _ => return,
    };
    let request = String::from_utf8_lossy(&buf[..n]);

    let first_line = request.lines().next().unwrap_or("");
    if !first_line.starts_with("GET /playback?") {
        let resp = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n";
        let _ = tcp.write_all(resp.as_bytes());
        return;
    }

    let query = first_line
        .split_whitespace()
        .nth(1)
        .unwrap_or("")
        .split('?')
        .nth(1)
        .unwrap_or("");

    let mut device_id = String::new();
    let mut file_path = String::new();

    for param in query.split('&') {
        if let Some(val) = param.strip_prefix("device_id=") {
            device_id = urlencoding::decode(val).unwrap_or_default().to_string();
        }
        if let Some(val) = param.strip_prefix("file_path=") {
            file_path = urlencoding::decode(val).unwrap_or_default().to_string();
        }
    }

    if device_id.is_empty() || file_path.is_empty() {
        let resp = "HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\n\r\n";
        let _ = tcp.write_all(resp.as_bytes());
        return;
    }

    let dev = match device::get_device(&device_id) {
        Some(d) => d,
        None => {
            let resp = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n";
            let _ = tcp.write_all(resp.as_bytes());
            return;
        }
    };

    let encoded_path = urlencoding::encode(&file_path);
    let encoded_pass = urlencoding::encode(&dev.password);
    let source_url = format!(
        "http://{}:{}@{}/cgi-bin/RPC_Loadfile/{}",
        dev.username, encoded_pass, dev.ip, encoded_path
    );

    // Spawn ffmpeg to fetch from device (with digest auth) and transcode to streamable MP4
    let mut child = match Command::new("ffmpeg")
        .args([
            "-rtsp_transport",
            "tcp",
            "-i",
            &source_url,
            "-c:v",
            "copy",
            "-c:a",
            "copy",
            "-f",
            "mp4",
            "-movflags",
            "+frag_keyframe+empty_moov",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .stdin(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            eprintln!("ffmpeg playback spawn failed: {}", e);
            let resp = "HTTP/1.1 500 Error\r\nContent-Length: 0\r\n\r\n";
            let _ = tcp.write_all(resp.as_bytes());
            return;
        }
    };

    let headers = "HTTP/1.1 200 OK\r\n\
        Content-Type: video/mp4\r\n\
        Cache-Control: no-cache\r\n\
        Access-Control-Allow-Origin: *\r\n\
        Connection: close\r\n\r\n";
    if tcp.write_all(headers.as_bytes()).is_err() {
        let _ = child.kill();
        return;
    }

    if let Some(mut stdout) = child.stdout.take() {
        let mut buf = [0u8; 65536];
        loop {
            match stdout.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    if tcp.write_all(&buf[..n]).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    }

    let _ = child.kill();
    let _ = child.wait();
}
