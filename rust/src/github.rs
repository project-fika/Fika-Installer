use crate::logger::Logger;
use crate::models::github::github_release::GitHubRelease;
use crate::utils::http_utils;

pub struct GitHub;

impl GitHub {
    pub fn get_releases_from_url(url: &str) -> Option<Vec<GitHubRelease>> {
        let json = match Self::get_http_content(url) {
            Ok(body) => body,
            Err(err) => {
                Logger::error(&err);
                return None;
            }
        };

        if let Ok(releases) = serde_json::from_str::<Vec<GitHubRelease>>(&json) {
            return Some(releases);
        }

        // Fall back to single release object if a `/releases/latest` URL is ever passed.
        match serde_json::from_str::<GitHubRelease>(&json) {
            Ok(release) => Some(vec![release]),
            Err(err) => {
                Logger::error(&err.to_string());
                None
            }
        }
    }

    pub fn get_http_content(url: &str) -> Result<String, String> {
        let agent = http_utils::build_standard_agent(None);
        let mut response = agent
            .get(url)
            .header("User-Agent", "FikaInstaller")
            .call()
            .map_err(|e| e.to_string())?;

        response
            .body_mut()
            .read_to_string()
            .map_err(|e| e.to_string())
    }
}
