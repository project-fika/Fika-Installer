use std::thread;
use std::time::{Duration, Instant};

use ureq::Agent;

use crate::models::enums::fika_ping_result::FikaPingResult;
use crate::models::fika::create_headless_profile_response::CreateHeadlessProfileResponse;
use crate::models::fika::fika_ping_response::FikaPingResponse;
use crate::utils::http_utils;

pub struct FikaRequestHandler {
    agent: Agent,
    base_url: String,
    api_key: String,
}

impl FikaRequestHandler {
    pub fn new(url: &str, api_key: &str) -> Self {
        let agent = http_utils::build_insecure_agent(Some(Duration::from_secs(15)));
        Self {
            agent,
            base_url: url.trim_end_matches('/').to_string(),
            api_key: api_key.to_string(),
        }
    }

    pub fn wait_for_connection(&self, timeout: Duration) -> bool {
        let check_interval = Duration::from_millis(500);
        let start_time = Instant::now();

        loop {
            let ping_response = self.ping();

            if ping_response.ping_result == FikaPingResult::Success {
                if ping_response.http_status_code == 200 {
                    break;
                } else {
                    return false;
                }
            }

            if start_time.elapsed() > timeout {
                return false;
            }

            thread::sleep(check_interval);
        }

        thread::sleep(Duration::from_secs(1));
        true
    }

    pub fn create_headless_profile(&self) -> Result<CreateHeadlessProfileResponse, String> {
        let endpoint = format!("{}/fika/api/createheadlessprofile", self.base_url);
        let mut response = self
            .agent
            .post(&endpoint)
            .header("Authorization", &format!("Bearer {}", self.api_key))
            .header("requestcompressed", "0")
            .header("Content-Type", "application/json")
            .send(b"null".as_slice())
            .map_err(|e| e.to_string())?;

        let status = response.status().as_u16();
        if !(200..300).contains(&status) {
            return Err(format!("HTTP {status}"));
        }

        let body_str = response
            .body_mut()
            .read_to_string()
            .map_err(|e| e.to_string())?;

        serde_json::from_str::<CreateHeadlessProfileResponse>(&body_str)
            .map_err(|e| e.to_string())
    }

    pub fn ping(&self) -> FikaPingResponse {
        let endpoint = format!("{}/fika/api/heartbeat", self.base_url);
        match self
            .agent
            .get(&endpoint)
            .header("Authorization", &format!("Bearer {}", self.api_key))
            .header("requestcompressed", "0")
            .call()
        {
            Ok(response) => FikaPingResponse::new(FikaPingResult::Success, response.status().as_u16()),
            Err(_) => FikaPingResponse::new(FikaPingResult::Failed, 408),
        }
    }
}
