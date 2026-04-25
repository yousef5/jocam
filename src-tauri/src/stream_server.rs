use crate::device;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use std::collections::HashMap;
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use tauri::{AppHandle, Emitter};

struct ActiveStream {
    stop: Arc<AtomicBool>,
}

impl Drop for ActiveStream {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

lazy_static::lazy_static! {
    static ref STREAMS: Mutex<HashMap<String, ActiveStream>> = Mutex::new(HashMap::new());
}

#[derive(Clone, serde::Serialize)]
pub struct FrameEvent {
    pub name: String,
    pub data: String, // base64-encoded JPEG
}

/// Start streaming frames for the given stream name via Tauri events.
/// Each JPEG frame is emitted as a `stream-frame` event with base64 data.
pub fn start_stream(app: &AppHandle, stream_name: &str) -> Result<(), String> {
    // Already active — no-op
    if STREAMS.lock().unwrap().contains_key(stream_name) {
        return Ok(());
    }

    let rtsp_url =
        build_rtsp_url(stream_name).ok_or_else(|| format!("Stream '{}' not found", stream_name))?;

    let stop = Arc::new(AtomicBool::new(false));
    let stop_clone = stop.clone();
    let name = stream_name.to_string();
    let app_clone = app.clone();

    std::thread::spawn(move || {
        let mut child = match Command::new("ffmpeg")
            .args([
                "-rtsp_transport",
                "tcp",
                "-i",
                &rtsp_url,
                "-f",
                "image2pipe",
                "-c:v",
                "mjpeg",
                "-q:v",
                "8",
                "-r",
                "12",
                "-an",
                "-",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .stdin(Stdio::null())
            .spawn()
        {
            Ok(c) => c,
            Err(e) => {
                eprintln!("ffmpeg spawn failed for {}: {}", name, e);
                return;
            }
        };

        let mut stdout = match child.stdout.take() {
            Some(s) => s,
            None => return,
        };

        let mut buffer: Vec<u8> = Vec::with_capacity(256 * 1024);
        let mut read_buf = [0u8; 65536];

        while !stop_clone.load(Ordering::Relaxed) {
            match stdout.read(&mut read_buf) {
                Ok(0) => break,
                Ok(n) => {
                    buffer.extend_from_slice(&read_buf[..n]);

                    // Extract the latest complete JPEG frame
                    if let Some(frame) = extract_last_jpeg(&mut buffer) {
                        let b64 = STANDARD.encode(&frame);
                        let _ = app_clone.emit(
                            "stream-frame",
                            FrameEvent {
                                name: name.clone(),
                                data: b64,
                            },
                        );
                    }

                    // Prevent unbounded growth if no frames found
                    if buffer.len() > 512 * 1024 {
                        buffer.clear();
                    }
                }
                Err(_) => break,
            }
        }

        let _ = child.kill();
        let _ = child.wait();

        // Remove from active streams on exit
        STREAMS.lock().unwrap().remove(&name);
    });

    STREAMS
        .lock()
        .unwrap()
        .insert(stream_name.to_string(), ActiveStream { stop });

    Ok(())
}

/// Start RTSP playback of a recording, emitting JPEG frames as events.
/// Uses the same mechanism as live streaming but with a playback RTSP URL.
pub fn start_playback(
    app: &AppHandle,
    playback_id: &str,
    device_id: &str,
    channel: u32,
    start_time: &str, // "2026_04_25_10_00_00"
    end_time: &str,
) -> Result<(), String> {
    // Stop existing playback with this ID
    stop_stream(playback_id);

    let dev = device::get_device(device_id).ok_or("Device not found")?;
    let encoded_pass = urlencoding::encode(&dev.password);
    let rtsp_url = format!(
        "rtsp://{}:{}@{}:554/cam/playback?channel={}&starttime={}&endtime={}",
        dev.username, encoded_pass, dev.ip, channel, start_time, end_time
    );

    let stop = Arc::new(AtomicBool::new(false));
    let stop_clone = stop.clone();
    let name = playback_id.to_string();
    let app_clone = app.clone();

    std::thread::spawn(move || {
        let mut child = match Command::new("ffmpeg")
            .args([
                "-rtsp_transport",
                "tcp",
                "-i",
                &rtsp_url,
                "-f",
                "image2pipe",
                "-c:v",
                "mjpeg",
                "-q:v",
                "5",
                "-r",
                "12",
                "-an",
                "-",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .stdin(Stdio::null())
            .spawn()
        {
            Ok(c) => c,
            Err(e) => {
                eprintln!("ffmpeg playback spawn failed for {}: {}", name, e);
                return;
            }
        };

        let mut stdout = match child.stdout.take() {
            Some(s) => s,
            None => return,
        };

        let mut buffer: Vec<u8> = Vec::with_capacity(256 * 1024);
        let mut read_buf = [0u8; 65536];

        while !stop_clone.load(Ordering::Relaxed) {
            match stdout.read(&mut read_buf) {
                Ok(0) => break,
                Ok(n) => {
                    buffer.extend_from_slice(&read_buf[..n]);

                    if let Some(frame) = extract_last_jpeg(&mut buffer) {
                        let b64 = STANDARD.encode(&frame);
                        let _ = app_clone.emit(
                            "stream-frame",
                            FrameEvent {
                                name: name.clone(),
                                data: b64,
                            },
                        );
                    }

                    if buffer.len() > 512 * 1024 {
                        buffer.clear();
                    }
                }
                Err(_) => break,
            }
        }

        let _ = child.kill();
        let _ = child.wait();
        STREAMS.lock().unwrap().remove(&name);
    });

    STREAMS
        .lock()
        .unwrap()
        .insert(playback_id.to_string(), ActiveStream { stop });

    Ok(())
}

/// Stop an active stream.
pub fn stop_stream(stream_name: &str) {
    if let Some(s) = STREAMS.lock().unwrap().remove(stream_name) {
        s.stop.store(true, Ordering::Relaxed);
    }
}

// ---------------------------------------------------------------------------
// JPEG frame extraction
// ---------------------------------------------------------------------------

/// Scan the buffer for complete JPEG frames (SOI 0xFFD8 → EOI 0xFFD9).
/// Returns the *last* complete frame and removes all consumed data from the buffer.
fn extract_last_jpeg(buffer: &mut Vec<u8>) -> Option<Vec<u8>> {
    let mut last_frame: Option<Vec<u8>> = None;

    loop {
        let soi = match find_marker(buffer, 0xFF, 0xD8, 0) {
            Some(p) => p,
            None => break,
        };
        let eoi = match find_marker(buffer, 0xFF, 0xD9, soi + 2) {
            Some(p) => p,
            None => break,
        };

        let end = eoi + 2;
        last_frame = Some(buffer[soi..end].to_vec());
        buffer.drain(..end);
    }

    last_frame
}

fn find_marker(buf: &[u8], b1: u8, b2: u8, offset: usize) -> Option<usize> {
    if buf.len() < 2 {
        return None;
    }
    for i in offset..buf.len() - 1 {
        if buf[i] == b1 && buf[i + 1] == b2 {
            return Some(i);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// RTSP URL builder
// ---------------------------------------------------------------------------

fn build_rtsp_url(stream_name: &str) -> Option<String> {
    let devices = device::load_devices();

    for dev in &devices {
        let base = dev
            .name
            .to_lowercase()
            .replace(' ', "_")
            .replace(['(', ')', '+'], "");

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
