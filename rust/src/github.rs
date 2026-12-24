use crate::logger::Logger;
use crate::models::github::github_release::GitHubRelease;
use crate::utils::http_utils;

pub struct GitHub;

impl GitHub {
    pub fn get_release_from_url(url: &str) -> Option<GitHubRelease> {
        match Self::get_http_content(url) {
            Ok(release_json) => match serde_json::from_str::<GitHubRelease>(&release_json) {
                Ok(release) => Some(release),
                Err(err) => {
                    Logger::error(&err.to_string());
                    None
                }
            },
            Err(err) => {
                Logger::error(&err);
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
