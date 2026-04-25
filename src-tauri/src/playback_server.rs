use crate::device;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::{Command, Stdio};

/// Start a local HTTP server on port 9081 for recording playback.
/// Uses RTSP playback from Dahua devices — streams in real time.
/// Endpoint: GET /playback?device_id=X&channel=N&start=YYYY_MM_DD_HH_MM_SS&end=YYYY_MM_DD_HH_MM_SS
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
    let mut channel = String::new();
    let mut start = String::new();
    let mut end = String::new();

    for param in query.split('&') {
        if let Some(val) = param.strip_prefix("device_id=") {
            device_id = urlencoding::decode(val).unwrap_or_default().to_string();
        } else if let Some(val) = param.strip_prefix("channel=") {
            channel = val.to_string();
        } else if let Some(val) = param.strip_prefix("start=") {
            start = urlencoding::decode(val).unwrap_or_default().to_string();
        } else if let Some(val) = param.strip_prefix("end=") {
            end = urlencoding::decode(val).unwrap_or_default().to_string();
        }
    }

    if device_id.is_empty() || channel.is_empty() || start.is_empty() || end.is_empty() {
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

    let encoded_pass = urlencoding::encode(&dev.password);
    let rtsp_url = format!(
        "rtsp://{}:{}@{}:554/cam/playback?channel={}&starttime={}&endtime={}",
        dev.username, encoded_pass, dev.ip, channel, start, end
    );

    // Stream recording via RTSP → ffmpeg → fragmented MP4 → TCP
    let mut child = match Command::new("ffmpeg")
        .args([
            "-loglevel",
            "error",
            "-rtsp_transport",
            "tcp",
            "-i",
            &rtsp_url,
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-an",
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

/// Convert "2026-04-25 10:00:08" to "2026_04_25_10_00_08" for RTSP playback URL
pub fn to_rtsp_time(datetime: &str) -> String {
    datetime
        .replace('-', "_")
        .replace(' ', "_")
        .replace(':', "_")
}
