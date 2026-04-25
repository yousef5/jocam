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

    // Try copy first (fast), fall back to transcode if copy fails
    if let Some(child) = try_ffmpeg(&source_url, true) {
        stream_response(&mut tcp, child);
    } else if let Some(child) = try_ffmpeg(&source_url, false) {
        stream_response(&mut tcp, child);
    } else {
        let resp = "HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\n\r\n";
        let _ = tcp.write_all(resp.as_bytes());
    }
}

fn try_ffmpeg(source_url: &str, copy_mode: bool) -> Option<std::process::Child> {
    let mut args = vec![
        "-y".to_string(),
        "-analyzeduration".to_string(),
        "10000000".to_string(),
        "-probesize".to_string(),
        "10000000".to_string(),
        "-i".to_string(),
        source_url.to_string(),
    ];

    if copy_mode {
        // Copy video, transcode audio to AAC (Dahua often uses G.711 which browsers can't play)
        args.extend_from_slice(&[
            "-c:v".to_string(),
            "copy".to_string(),
            "-c:a".to_string(),
            "aac".to_string(),
        ]);
    } else {
        // Full transcode for maximum compatibility
        args.extend_from_slice(&[
            "-c:v".to_string(),
            "libx264".to_string(),
            "-preset".to_string(),
            "ultrafast".to_string(),
            "-crf".to_string(),
            "23".to_string(),
            "-c:a".to_string(),
            "aac".to_string(),
            "-b:a".to_string(),
            "128k".to_string(),
        ]);
    }

    args.extend_from_slice(&[
        "-f".to_string(),
        "mp4".to_string(),
        "-movflags".to_string(),
        "+frag_keyframe+empty_moov".to_string(),
        "-an".to_string(), // skip audio for now — Dahua audio codecs are problematic
        "pipe:1".to_string(),
    ]);

    match Command::new("ffmpeg")
        .args(&args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(Stdio::null())
        .spawn()
    {
        Ok(child) => Some(child),
        Err(e) => {
            eprintln!("ffmpeg playback spawn failed: {}", e);
            None
        }
    }
}

fn stream_response(tcp: &mut std::net::TcpStream, mut child: std::process::Child) {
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
