use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpstreamStatus {
    Healthy,
    Limit,
    Down,
}

#[derive(Debug, Clone)]
pub struct HealthClient {
    client: reqwest::blocking::Client,
    timeout: Duration,
}

impl Default for HealthClient {
    fn default() -> Self {
        Self::new()
    }
}

impl HealthClient {
    pub fn new() -> Self {
        Self::with_timeout(Duration::from_secs(8))
    }

    pub fn with_timeout(timeout: Duration) -> Self {
        let client = reqwest::blocking::Client::builder()
            .user_agent("openibox")
            .build()
            .unwrap_or_else(|_| reqwest::blocking::Client::new());
        HealthClient { client, timeout }
    }

    fn get(&self, url: &str, timeout: Duration) -> Result<(u16, String), String> {
        let resp = self
            .client
            .get(url)
            .timeout(timeout)
            .send()
            .map_err(|e| e.to_string())?;
        let status = resp.status().as_u16();
        let body = resp.text().unwrap_or_default();
        Ok((status, body))
    }

    pub fn tunnel_healthy(&self, url: &str) -> bool {
        if url.trim().is_empty() {
            return false;
        }
        let target = format!("{}/api/health", url.trim_end_matches('/'));
        match self.get(&target, self.timeout) {
            Ok((status, body)) => {
                status < 500 && (status == 200 || body.to_ascii_lowercase().contains("ok"))
            }
            Err(_) => false,
        }
    }

    pub fn keep_alive(&self, url: &str) -> bool {
        if url.trim().is_empty() {
            return false;
        }
        let target = format!("{}/api/health", url.trim_end_matches('/'));
        match self.get(&target, self.timeout) {
            Ok((status, _)) => status < 500,
            Err(_) => false,
        }
    }

    pub fn upstream_status(&self, url: &str) -> UpstreamStatus {
        if url.trim().is_empty() {
            return UpstreamStatus::Down;
        }
        let target = format!("{}/v1/models", url.trim_end_matches('/'));
        match self.get(&target, self.timeout.max(Duration::from_secs(10))) {
            Ok((401, _)) => UpstreamStatus::Healthy,
            Ok((402 | 429, _)) => UpstreamStatus::Limit,
            Ok((200, body)) => {
                let b = body.to_ascii_lowercase();
                if b.contains("rate limit")
                    || b.contains("quota exceeded")
                    || b.contains("limit exceeded")
                    || b.contains("insufficient_quota")
                {
                    UpstreamStatus::Limit
                } else if b.contains("data") || b.contains("model") {
                    UpstreamStatus::Healthy
                } else {
                    UpstreamStatus::Down
                }
            }
            Ok(_) | Err(_) => UpstreamStatus::Down,
        }
    }

    pub fn upstream_healthy(&self, url: &str) -> bool {
        matches!(self.upstream_status(url), UpstreamStatus::Healthy)
    }

    pub fn is_fully_healthy(&self, url: &str) -> bool {
        self.tunnel_healthy(url) && self.upstream_healthy(url)
    }
}
