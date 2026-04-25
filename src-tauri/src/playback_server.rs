use crate::device;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;

/// Get the temp directory for cached recordings
fn cache_dir() -> PathBuf {
    std::env::temp_dir().join("jocam_playback")
}

/// Prepare a recording for playback: fetch from device via ffmpeg, save as MP4.
/// Returns the filename (not full path) of the cached file.
pub fn prepare_recording(device_id: &str, file_path: &str) -> Result<String, String> {
    let dev = device::get_device(device_id).ok_or("Device not found")?;
    let dir = cache_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    // Stable filename from hash of device_id + file_path
    let mut hasher = DefaultHasher::new();
    device_id.hash(&mut hasher);
    file_path.hash(&mut hasher);
    let hash_val = hasher.finish();
    let filename = format!("{:x}.mp4", hash_val);
    let out_path = dir.join(&filename);

    // Return cached file if it already exists
    if out_path.exists() && std::fs::metadata(&out_path).map(|m| m.len() > 0).unwrap_or(false) {
        return Ok(filename);
    }

    // URL-encode each path segment (preserving /) for special chars like [ ] @
    let encoded_file_path: String = file_path
        .split('/')
        .map(|seg| urlencoding::encode(seg).into_owned())
        .collect::<Vec<_>>()
        .join("/");
    let download_url = format!(
        "http://{}/cgi-bin/RPC_Loadfile{}",
        dev.ip, encoded_file_path
    );
    let credentials = format!("{}:{}", dev.username, dev.password);
    let out_str = out_path.to_string_lossy().to_string();

    // Step 1: Download raw .dav file using curl (reliable digest auth)
    let raw_path = dir.join(format!("{:x}.dav", hash_val));
    let raw_str = raw_path.to_string_lossy().to_string();

    let output = std::process::Command::new("curl")
        .args([
            "--digest",
            "-g", // disable glob parsing for [ ] in filenames
            "-u",
            &credentials,
            "-o",
            &raw_str,
            "-s",
            "--fail",
            "-L",
            "--max-time",
            "300",
            &download_url,
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("curl error: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let _ = std::fs::remove_file(&raw_path);
        return Err(format!(
            "Download failed (curl exit {}): {}",
            output.status.code().unwrap_or(-1),
            stderr.chars().take(500).collect::<String>()
        ));
    }

    // Step 2: Convert .dav to .mp4 with ffmpeg (local file, no network)
    let output = std::process::Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-i",
            &raw_str,
            "-c:v",
            "copy",
            "-an",
            "-f",
            "mp4",
            "-movflags",
            "+faststart",
            &out_str,
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("ffmpeg error: {}", e))?;

    // Clean up raw .dav file
    let _ = std::fs::remove_file(&raw_path);

    if output.status.success() {
        return Ok(filename);
    }

    // Fallback: full transcode if copy failed
    // Re-download not needed — use the mp4 attempt's error to decide
    let stderr = String::from_utf8_lossy(&output.stderr);
    let _ = std::fs::remove_file(&out_path);
    Err(format!(
        "ffmpeg conversion failed: {}",
        stderr.chars().take(1000).collect::<String>()
    ))
}

/// Serve a cached recording file for the playback:// protocol.
/// Supports HTTP Range requests for seeking.
pub fn serve_file(
    request: &http::Request<Vec<u8>>,
) -> http::Response<Vec<u8>> {
    let path = request.uri().path().trim_start_matches('/');
    let decoded = urlencoding::decode(path).unwrap_or_default();

    // Sanitize: only allow filenames, no path traversal
    let filename = decoded
        .rsplit('/')
        .next()
        .unwrap_or("");

    if filename.is_empty() || filename.contains("..") {
        return http::Response::builder()
            .status(400)
            .body(Vec::new())
            .unwrap();
    }

    let file_path = cache_dir().join(filename);
    let data = match std::fs::read(&file_path) {
        Ok(d) => d,
        Err(_) => {
            return http::Response::builder()
                .status(404)
                .body(b"File not found".to_vec())
                .unwrap();
        }
    };

    let total = data.len();

    // Handle Range request for seeking
    if let Some(range_val) = request
        .headers()
        .get("range")
        .and_then(|v| v.to_str().ok())
    {
        if let Some(range) = range_val.strip_prefix("bytes=") {
            let parts: Vec<&str> = range.splitn(2, '-').collect();
            let start: usize = parts[0].parse().unwrap_or(0);
            let end: usize = if parts.len() > 1 && !parts[1].is_empty() {
                parts[1].parse().unwrap_or(total.saturating_sub(1))
            } else {
                total.saturating_sub(1)
            };
            let end = end.min(total.saturating_sub(1));

            if start >= total {
                return http::Response::builder()
                    .status(416)
                    .header("content-range", format!("bytes */{}", total))
                    .body(Vec::new())
                    .unwrap();
            }

            let slice = data[start..=end].to_vec();
            return http::Response::builder()
                .status(206)
                .header("content-type", "video/mp4")
                .header(
                    "content-range",
                    format!("bytes {}-{}/{}", start, end, total),
                )
                .header("accept-ranges", "bytes")
                .header("content-length", slice.len().to_string())
                .body(slice)
                .unwrap();
        }
    }

    // Full response
    http::Response::builder()
        .status(200)
        .header("content-type", "video/mp4")
        .header("accept-ranges", "bytes")
        .header("content-length", total.to_string())
        .body(data)
        .unwrap()
}
