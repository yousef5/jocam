use crate::device::{Channel, Device};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recording {
    pub file_path: String,
    pub channel: u32,
    pub start_time: String,
    pub end_time: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectionResult {
    pub success: bool,
    pub message: String,
    pub channel_count: Option<u32>,
}

pub struct DahuaClient {
    client: reqwest::Client,
    ip: String,
    username: String,
    password: String,
}

impl DahuaClient {
    pub fn new(device: &Device) -> Self {
        Self {
            client: reqwest::Client::new(),
            ip: device.ip.clone(),
            username: device.username.clone(),
            password: device.password.clone(),
        }
    }

    pub fn from_credentials(ip: &str, username: &str, password: &str) -> Self {
        Self {
            client: reqwest::Client::new(),
            ip: ip.to_string(),
            username: username.to_string(),
            password: password.to_string(),
        }
    }

    fn base_url(&self) -> String {
        format!("http://{}", self.ip)
    }

    async fn digest_get(&self, path: &str) -> Result<String, String> {
        let url = format!("{}{}", self.base_url(), path);
        let resp = self.client.get(&url).send().await.map_err(|e| e.to_string())?;

        if resp.status() == 200 {
            return resp.text().await.map_err(|e| e.to_string());
        }
        if resp.status() != 401 {
            return Err(format!("Unexpected status: {}", resp.status()));
        }

        let www_auth = resp.headers().get("www-authenticate")
            .ok_or("No WWW-Authenticate header")?
            .to_str().map_err(|e| e.to_string())?.to_string();

        // digest_auth expects the URI path, not the full URL
        let context = digest_auth::AuthContext::new(&self.username, &self.password, path);
        let mut prompt = digest_auth::parse(&www_auth).map_err(|e| e.to_string())?;
        let answer = prompt.respond(&context).map_err(|e| e.to_string())?;

        let resp = self.client.get(&url)
            .header("Authorization", answer.to_header_string())
            .send().await.map_err(|e| e.to_string())?;

        if resp.status() != 200 {
            return Err(format!("Auth failed: {}", resp.status()));
        }
        resp.text().await.map_err(|e| e.to_string())
    }

    async fn digest_get_bytes(&self, path: &str) -> Result<Vec<u8>, String> {
        let url = format!("{}{}", self.base_url(), path);
        let resp = self.client.get(&url).send().await.map_err(|e| e.to_string())?;

        if resp.status() == 200 {
            return resp.bytes().await.map(|b| b.to_vec()).map_err(|e| e.to_string());
        }
        if resp.status() != 401 {
            return Err(format!("Unexpected status: {}", resp.status()));
        }

        let www_auth = resp.headers().get("www-authenticate")
            .ok_or("No WWW-Authenticate header")?
            .to_str().map_err(|e| e.to_string())?.to_string();

        // digest_auth expects the URI path, not the full URL
        let context = digest_auth::AuthContext::new(&self.username, &self.password, path);
        let mut prompt = digest_auth::parse(&www_auth).map_err(|e| e.to_string())?;
        let answer = prompt.respond(&context).map_err(|e| e.to_string())?;

        let resp = self.client.get(&url)
            .header("Authorization", answer.to_header_string())
            .send().await.map_err(|e| e.to_string())?;

        resp.bytes().await.map(|b| b.to_vec()).map_err(|e| e.to_string())
    }

    pub async fn test_connection(&self) -> ConnectionResult {
        // Use getDeviceType as it's supported on all Dahua devices
        match self.digest_get("/cgi-bin/magicBox.cgi?action=getDeviceType").await {
            Ok(body) => {
                let device_type = parse_key_value(&body, "type").unwrap_or_default();
                // Try to get channel count via ChannelTitle
                let channel_count = match self.digest_get("/cgi-bin/configManager.cgi?action=getConfig&name=ChannelTitle").await {
                    Ok(ch_body) => {
                        let max_ch = ch_body.lines()
                            .filter(|l| l.contains("ChannelTitle[") && l.contains("].Name="))
                            .count() as u32;
                        if max_ch > 0 { Some(max_ch) } else { None }
                    }
                    Err(_) => None,
                };
                let msg = if device_type.is_empty() {
                    "Connected successfully".to_string()
                } else {
                    format!("Connected - {}", device_type)
                };
                ConnectionResult { success: true, message: msg, channel_count }
            }
            Err(e) => ConnectionResult { success: false, message: e, channel_count: None },
        }
    }

    pub async fn detect_channels(&self) -> Result<Vec<Channel>, String> {
        // Use ChannelTitle config which is supported across all Dahua firmware
        let body = self.digest_get("/cgi-bin/configManager.cgi?action=getConfig&name=ChannelTitle").await?;

        let mut channels = Vec::new();
        for line in body.lines() {
            let trimmed = line.trim();
            // Parse lines like: table.ChannelTitle[0].Name=CAM 1
            if let Some(rest) = trimmed.strip_prefix("table.ChannelTitle[") {
                if let Some(idx_end) = rest.find(']') {
                    if let Ok(idx) = rest[..idx_end].parse::<u32>() {
                        if rest[idx_end..].starts_with("].Name=") {
                            let name = rest[idx_end + 7..].to_string();
                            // Channel numbers are 1-based, indices are 0-based
                            let number = idx + 1;
                            // Avoid duplicates
                            if !channels.iter().any(|c: &Channel| c.number == number) {
                                channels.push(Channel {
                                    number,
                                    name: if name.is_empty() { format!("Channel {}", number) } else { name },
                                    enabled: true,
                                });
                            }
                        }
                    }
                }
            }
        }

        if channels.is_empty() {
            // Fallback: try getProductDefinition
            if let Ok(body) = self.digest_get("/cgi-bin/magicBox.cgi?action=getProductDefinition&name=MaxVideoInputNum").await {
                let max = parse_key_value(&body, "table.MaxVideoInputNum")
                    .and_then(|v| v.parse::<u32>().ok()).unwrap_or(1);
                channels = (1..=max).map(|n| Channel {
                    number: n, name: format!("Channel {}", n), enabled: true,
                }).collect();
            }
        }

        if channels.is_empty() {
            channels.push(Channel { number: 1, name: "Channel 1".into(), enabled: true });
        }

        Ok(channels)
    }

    pub async fn ptz_control(&self, channel: u32, action: &str, speed: u8) -> Result<bool, String> {
        self.digest_get(&format!(
            "/cgi-bin/ptz.cgi?action=start&channel={}&code={}&arg1=0&arg2={}&arg3=0",
            channel, action, speed
        )).await?;
        Ok(true)
    }

    pub async fn ptz_stop(&self, channel: u32, action: &str) -> Result<bool, String> {
        self.digest_get(&format!(
            "/cgi-bin/ptz.cgi?action=stop&channel={}&code={}&arg1=0&arg2=0&arg3=0",
            channel, action
        )).await?;
        Ok(true)
    }

    pub async fn snapshot(&self, channel: u32) -> Result<Vec<u8>, String> {
        self.digest_get_bytes(&format!("/cgi-bin/snapshot.cgi?channel={}", channel)).await
    }

    pub async fn search_recordings(&self, channel: u32, start: &str, end: &str) -> Result<Vec<Recording>, String> {
        let body = self.digest_get("/cgi-bin/mediaFileFind.cgi?action=factory.create").await?;
        let object_id = parse_key_value(&body, "result").ok_or("Failed to create search session")?;

        self.digest_get(&format!(
            "/cgi-bin/mediaFileFind.cgi?action=findFile&object={}&condition.Channel={}&condition.StartTime={}&condition.EndTime={}&condition.Types[0]=dav&condition.Flag[0]=Event&condition.Flag[1]=Manual",
            object_id, channel, start, end
        )).await?;

        let mut recordings = Vec::new();
        loop {
            let body = self.digest_get(&format!(
                "/cgi-bin/mediaFileFind.cgi?action=findNextFile&object={}&count=100", object_id
            )).await?;

            if body.contains("found=0") { break; }

            let count = parse_key_value(&body, "found")
                .and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);

            for i in 0..count {
                let file_path = parse_key_value(&body, &format!("items[{}].FilePath", i)).unwrap_or_default();
                let start_time = parse_key_value(&body, &format!("items[{}].StartTime", i)).unwrap_or_default();
                let end_time = parse_key_value(&body, &format!("items[{}].EndTime", i)).unwrap_or_default();
                let size = parse_key_value(&body, &format!("items[{}].Length", i))
                    .and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);

                if !file_path.is_empty() {
                    recordings.push(Recording { file_path, channel, start_time, end_time, size });
                }
            }
            if count < 100 { break; }
        }

        let _ = self.digest_get(&format!("/cgi-bin/mediaFileFind.cgi?action=close&object={}", object_id)).await;
        Ok(recordings)
    }

    pub fn download_clip(
        &self,
        file_path: &str,
        start_offset: f64,
        duration: f64,
    ) -> Result<Vec<u8>, String> {
        let source_url = format!(
            "http://{}:{}@{}/cgi-bin/RPC_Loadfile{}",
            self.username,
            urlencoding::encode(&self.password),
            self.ip,
            file_path
        );

        let child = std::process::Command::new("ffmpeg")
            .args([
                "-loglevel", "error",
                "-ss", &format!("{:.2}", start_offset),
                "-i", &source_url,
                "-t", &format!("{:.2}", duration),
                "-c", "copy",
                "-f", "mp4",
                "-movflags", "+faststart",
                "pipe:1",
            ])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .stdin(std::process::Stdio::null())
            .spawn()
            .map_err(|e| format!("Failed to start ffmpeg: {}", e))?;

        let output = child.wait_with_output().map_err(|e| format!("ffmpeg error: {}", e))?;

        if !output.status.success() {
            // Retry with re-encoding if copy mode failed
            let child = std::process::Command::new("ffmpeg")
                .args([
                    "-loglevel", "error",
                    "-ss", &format!("{:.2}", start_offset),
                    "-i", &source_url,
                    "-t", &format!("{:.2}", duration),
                    "-c:v", "libx264",
                    "-preset", "fast",
                    "-an",
                    "-f", "mp4",
                    "-movflags", "+frag_keyframe+empty_moov",
                    "pipe:1",
                ])
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .stdin(std::process::Stdio::null())
                .spawn()
                .map_err(|e| format!("Failed to start ffmpeg (transcode): {}", e))?;

            let output = child.wait_with_output().map_err(|e| format!("ffmpeg transcode error: {}", e))?;
            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                return Err(format!("ffmpeg failed: {}", stderr.chars().take(500).collect::<String>()));
            }
            return Ok(output.stdout);
        }

        Ok(output.stdout)
    }
}

fn parse_key_value(body: &str, key: &str) -> Option<String> {
    for line in body.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix(key) {
            if let Some(value) = rest.strip_prefix('=') {
                return Some(value.trim().to_string());
            }
        }
    }
    None
}
