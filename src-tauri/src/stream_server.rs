use crate::device;
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::collections::HashMap;
use std::io::Write;
use std::net::TcpListener;

struct StreamProcess {
    child: Child,
}

impl Drop for StreamProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

lazy_static::lazy_static! {
    static ref STREAMS: Arc<Mutex<HashMap<String, Arc<Mutex<StreamProcess>>>>> =
        Arc::new(Mutex::new(HashMap::new()));
}

/// Start the MJPEG HTTP server on port 9080
/// Each stream is served at /stream?name=<stream_name>
pub fn start_server() {
    std::thread::spawn(|| {
        let listener = match TcpListener::bind("127.0.0.1:9080") {
            Ok(l) => l,
            Err(e) => {
                eprintln!("Stream server failed to bind: {}", e);
                return;
            }
        };
        println!("Stream server listening on http://127.0.0.1:9080");

        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || {
                handle_connection(stream);
            });
        }
    });
}

fn handle_connection(mut tcp: std::net::TcpStream) {
    let mut buf = [0u8; 2048];
    let n = match tcp.read(&mut buf) {
        Ok(n) => n,
        Err(_) => return,
    };
    let request = String::from_utf8_lossy(&buf[..n]);

    // Parse GET /stream?name=xxx
    let first_line = request.lines().next().unwrap_or("");
    if !first_line.starts_with("GET /stream?") {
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

    let mut stream_name = String::new();
    for param in query.split('&') {
        if let Some(val) = param.strip_prefix("name=") {
            stream_name = urlencoding::decode(val).unwrap_or_default().to_string();
        }
    }

    if stream_name.is_empty() {
        let resp = "HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\n\r\n";
        let _ = tcp.write_all(resp.as_bytes());
        return;
    }

    // Find the device and build RTSP URL
    let rtsp_url = build_rtsp_url(&stream_name);
    if rtsp_url.is_none() {
        let resp = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n";
        let _ = tcp.write_all(resp.as_bytes());
        return;
    }
    let rtsp_url = rtsp_url.unwrap();

    // Start ffmpeg for this stream
    let mut child = match Command::new("ffmpeg")
        .args([
            "-rtsp_transport", "tcp",
            "-i", &rtsp_url,
            "-f", "mpjpeg",
            "-q:v", "8",
            "-r", "12",
            "-an",
            "-fps_mode", "drop",
            "-",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .stdin(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Failed to start ffmpeg: {}", e);
            let resp = "HTTP/1.1 500 Error\r\nContent-Length: 0\r\n\r\n";
            let _ = tcp.write_all(resp.as_bytes());
            return;
        }
    };

    // Send HTTP response headers
    let headers = "HTTP/1.1 200 OK\r\n\
        Content-Type: multipart/x-mixed-replace; boundary=ffmpeg\r\n\
        Cache-Control: no-cache\r\n\
        Access-Control-Allow-Origin: *\r\n\
        Connection: close\r\n\r\n";
    if tcp.write_all(headers.as_bytes()).is_err() {
        let _ = child.kill();
        return;
    }

    // Pipe ffmpeg stdout to TCP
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
}

fn build_rtsp_url(stream_name: &str) -> Option<String> {
    let devices = device::load_devices();

    for dev in &devices {
        let base = dev.name.to_lowercase().replace(' ', "_");
        let base = base.replace(['(', ')', '+'], "");

        for ch in &dev.channels {
            if !ch.enabled {
                continue;
            }
            let main_name = format!("{}_ch{}", base, ch.number);
            let sub_name = format!("{}_ch{}_sub", base, ch.number);
            let encoded_pass = urlencoding::encode(&dev.password);

            if stream_name == main_name {
                return Some(format!(
                    "rtsp://{}:{}@{}:554/cam/realmonitor?channel={}&subtype=0",
                    dev.username, encoded_pass, dev.ip, ch.number
                ));
            }
            if stream_name == sub_name {
                return Some(format!(
                    "rtsp://{}:{}@{}:554/cam/realmonitor?channel={}&subtype=1",
                    dev.username, encoded_pass, dev.ip, ch.number
                ));
            }
        }
    }
    None
}
