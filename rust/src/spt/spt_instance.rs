use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::logger::Logger;
use crate::models::spt::spt_profile::SptProfile;
use crate::spt::spt_utils::SptUtils;
use crate::utils::json_utils::JsonUtils;

pub struct SptInstance {
    profiles_path: PathBuf,
    launcher_config_path: PathBuf,
    pub client_path: PathBuf,
    pub spt_path: PathBuf,
    pub server_exe_path: PathBuf,
    pub profiles: Vec<SptProfile>,
}

impl SptInstance {
    pub fn new(path: &Path) -> Self {
        let client_path = path.to_path_buf();
        let spt_path = SptUtils::resolve_spt_runtime_dir(&client_path);
        let server_exe_path = SptUtils::resolve_server_exe(&spt_path);
        let profiles_path = spt_path.join("user").join("profiles");
        let launcher_config_path = spt_path.join("user").join("launcher").join("config.json");

        let mut instance = Self {
            profiles_path,
            launcher_config_path,
            client_path,
            spt_path,
            server_exe_path,
            profiles: Vec::new(),
        };

        instance.load_profiles();
        instance
    }

    pub fn load_profiles(&mut self) {
        let mut spt_profiles = Vec::new();

        if self.profiles_path.is_dir()
            && let Ok(entries) = fs::read_dir(&self.profiles_path)
        {
            for entry in entries.flatten() {
                let profile_path = entry.path();
                if profile_path.is_file()
                    && let Some(profile) = self.get_profile_from_json(&profile_path)
                {
                    spt_profiles.push(profile);
                }
            }
        }

        self.profiles = spt_profiles;
    }

    pub fn get_profile_from_json(&self, spt_profile_path: &Path) -> Option<SptProfile> {
        if !spt_profile_path.is_file() {
            return None;
        }

        let content = match fs::read_to_string(spt_profile_path) {
            Ok(c) => c,
            Err(err) => {
                Logger::error(&format!(
                    "Failed to read profile: {}. {}",
                    spt_profile_path.display(),
                    err
                ));
                return None;
            }
        };

        let profile: Value = match serde_json::from_str(&content) {
            Ok(v) => v,
            Err(err) => {
                Logger::error(&format!(
                    "Failed to read profile: {}. {}",
                    spt_profile_path.display(),
                    err
                ));
                return None;
            }
        };

        let id = profile
            .get("info")
            .and_then(|info| info.get("id"))
            .and_then(Value::as_str)?;
        let username = profile
            .get("info")
            .and_then(|info| info.get("username"))
            .and_then(Value::as_str)?;

        let headless = username.starts_with("headless_");
        Some(SptProfile::new(
            id.to_string(),
            username.to_string(),
            headless,
        ))
    }

    #[allow(dead_code)]
    pub fn get_profile(&self, profile_id: &str) -> Option<&SptProfile> {
        self.profiles.iter().find(|p| p.profile_id == profile_id)
    }

    pub fn get_headless_profiles(&self) -> Vec<SptProfile> {
        self.profiles
            .iter()
            .filter(|p| p.headless)
            .cloned()
            .collect()
    }

    pub fn get_launcher_config(&self) -> Option<Value> {
        if self.launcher_config_path.is_file() {
            JsonUtils::deserialize_from_file::<Value>(&self.launcher_config_path)
        } else {
            None
        }
    }

    pub fn set_launcher_config(&self, launcher_config: &Value) -> bool {
        JsonUtils::serialize_to_file(&self.launcher_config_path, launcher_config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_and_filters_headless_profiles() {
        let temp = std::env::temp_dir().join(format!("fika_test_spt_{}", std::process::id()));
        let profiles_dir = temp.join("SPT_Runtime").join("user").join("profiles");
        let launcher_dir = temp.join("SPT_Runtime").join("user").join("launcher");
        fs::create_dir_all(&profiles_dir).unwrap();
        fs::create_dir_all(&launcher_dir).unwrap();

        fs::write(
            profiles_dir.join("650000000000000000000001.json"),
            r#"{"info": {"id": "650000000000000000000001", "username": "player1"}}"#,
        )
        .unwrap();
        fs::write(
            profiles_dir.join("650000000000000000000002.json"),
            r#"{"info": {"id": "650000000000000000000002", "username": "headless_1"}}"#,
        )
        .unwrap();
        fs::write(
            launcher_dir.join("config.json"),
            r#"{"IsDevMode": false, "GamePath": "", "Server": {"Url": "http://localhost"}}"#,
        )
        .unwrap();

        let instance = SptInstance::new(&temp);
        assert_eq!(instance.profiles.len(), 2);
        let headless = instance.get_headless_profiles();
        assert_eq!(headless.len(), 1);
        assert_eq!(headless[0].profile_id, "650000000000000000000002");

        let mut cfg = instance.get_launcher_config().expect("launcher config");
        cfg["IsDevMode"] = serde_json::json!(true);
        assert!(instance.set_launcher_config(&cfg));

        let reloaded = instance.get_launcher_config().expect("reloaded config");
        assert_eq!(reloaded["IsDevMode"], true);

        let _ = fs::remove_dir_all(&temp);
    }
}
