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
        match self.digest_get("/cgi-bin/magicBox.cgi?action=getProductDefinition&name=MaxVideoInputNum").await {
            Ok(body) => {
                let count = parse_key_value(&body, "table.MaxVideoInputNum")
                    .and_then(|v| v.parse::<u32>().ok());
                ConnectionResult { success: true, message: "Connected successfully".into(), channel_count: count }
            }
            Err(e) => ConnectionResult { success: false, message: e, channel_count: None },
        }
    }

    pub async fn detect_channels(&self) -> Result<Vec<Channel>, String> {
        let body = self.digest_get("/cgi-bin/magicBox.cgi?action=getProductDefinition&name=MaxVideoInputNum").await?;
        let max = parse_key_value(&body, "table.MaxVideoInputNum")
            .and_then(|v| v.parse::<u32>().ok()).unwrap_or(1);

        Ok((1..=max).map(|n| Channel {
            number: n, name: format!("Channel {}", n), enabled: true,
        }).collect())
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
