use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::fika::fika_request_handler::FikaRequestHandler;
use crate::logger::Logger;
use crate::spt::spt_instance::SptInstance;
use crate::spt::spt_server::SptServer;
use crate::utils::json_utils::JsonUtils;
use crate::utils::proc_utils::ProcUtils;

pub struct FikaHeadless {
    fika_server_mod_path: PathBuf,
    fika_server_scripts_folder: PathBuf,
    fika_server_config_path: PathBuf,
    spt_server: SptServer,
    headless_profile_count: usize,
    headless_profile_id: Option<String>,
}

impl FikaHeadless {
    pub fn new(spt_instance: &SptInstance) -> Self {
        let fika_server_mod_path = spt_instance
            .spt_path
            .join("user")
            .join("mods")
            .join("fika-server");
        let fika_server_scripts_folder = fika_server_mod_path.join("assets").join("scripts");
        let fika_server_config_path = fika_server_mod_path
            .join("assets")
            .join("configs")
            .join("fika.jsonc");
        let spt_server = SptServer::new(spt_instance);
        let headless_profile_count = spt_instance.get_headless_profiles().len();

        Self {
            fika_server_mod_path,
            fika_server_scripts_folder,
            fika_server_config_path,
            spt_server,
            headless_profile_count,
            headless_profile_id: None,
        }
    }

    fn is_spt_server_running() -> bool {
        ProcUtils::is_process_running("SPT.Server")
            || ProcUtils::is_process_running("SPT.Server.Linux")
    }

    pub fn create_headless_profile(&mut self) -> Option<String> {
        let mut spt_server_running = Self::is_spt_server_running();

        if spt_server_running {
            Logger::warning(
                "SPT Server is currently running. Please close it to continue the installation.",
            );
        }

        while spt_server_running {
            thread::sleep(Duration::from_millis(500));
            spt_server_running = Self::is_spt_server_running();
        }

        let mut fika_server_config = self.load_fika_server_config()?;

        // Ensure that we set the headless amount to the current value to avoid generating multiple headless profiles
        self.set_headless_amount(&mut fika_server_config, self.headless_profile_count);

        let http_config = fika_server_config
            .get("server")
            .and_then(|s| s.get("SPT"))
            .and_then(|spt| spt.get("http"));

        let ip_opt = http_config
            .and_then(|h| h.get("ip"))
            .and_then(Value::as_str)
            .map(str::to_string);
        let port_opt = http_config
            .and_then(|h| h.get("port"))
            .and_then(Value::as_u64);
        let api_key_opt = fika_server_config
            .get("server")
            .and_then(|s| s.get("apiKey"))
            .and_then(Value::as_str)
            .map(str::to_string);

        let (Some(mut ip), Some(port), Some(api_key)) = (ip_opt, port_opt, api_key_opt) else {
            Logger::error("Invalid configuration in Fika Server config file.");
            return None;
        };

        if ip.is_empty() || api_key.is_empty() {
            Logger::error("Invalid configuration in Fika Server config file.");
            return None;
        }

        if ip == "0.0.0.0" {
            ip = "127.0.0.1".to_string();
        }

        Logger::log("Creating headless profile...");

        if !self.spt_server.start() {
            return None;
        }

        let fika_request_handler = FikaRequestHandler::new(&format!("https://{ip}:{port}"), &api_key);

        if !fika_request_handler.wait_for_connection(Duration::from_secs(60)) {
            self.spt_server.stop();
            Logger::error("Connection to SPT Server failed.");
            return None;
        }

        match fika_request_handler.create_headless_profile() {
            Ok(response) => {
                if !response.id.is_empty() {
                    self.headless_profile_id = Some(response.id);
                }
            }
            Err(err) => {
                Logger::error(&format!(
                    "An error occurred when requesting CreateHeadlessProfile. {err}"
                ));
            }
        }

        self.spt_server.stop();

        let profile_id = self.headless_profile_id.clone().filter(|id| !id.is_empty())?;

        // Increase the headless profile amount
        self.set_headless_amount(&mut fika_server_config, self.headless_profile_count + 1);

        Some(profile_id)
    }

    pub fn copy_headless_config(&self, profile_id: &str, dest_path: &Path) -> bool {
        let headless_config_file_name = "HeadlessConfig.json";
        let headless_config_path = self
            .fika_server_scripts_folder
            .join(profile_id)
            .join(headless_config_file_name);

        if headless_config_path.is_file() {
            let headless_config_dest_path = dest_path.join(headless_config_file_name);
            if let Err(err) = fs::copy(&headless_config_path, &headless_config_dest_path) {
                Logger::error_confirm(&err.to_string(), true);
                return false;
            }
            true
        } else {
            Logger::error_confirm(
                &format!("Couldn't find HeadlessConfig.json for profile id {profile_id}!"),
                true,
            );
            false
        }
    }

    pub fn is_fika_server_installed(&self) -> bool {
        self.fika_server_mod_path.is_dir()
    }

    fn load_fika_server_config(&mut self) -> Option<Value> {
        if !self.is_fika_server_config_found() {
            Logger::log("Generating Fika config file...");

            if !self.spt_server.start() {
                return None;
            }

            let created = self.wait_for_fika_config_create(Duration::from_secs(60));
            self.spt_server.stop();

            if !created {
                Logger::error("Fika Server config file was not found.");
                return None;
            }
        }

        JsonUtils::deserialize_from_file::<Value>(&self.fika_server_config_path)
    }

    fn set_headless_amount(&self, fika_server_config: &mut Value, amount: usize) -> bool {
        if let Some(profiles) = fika_server_config
            .get_mut("headless")
            .and_then(|h| h.get_mut("profiles"))
            .and_then(Value::as_object_mut)
        {
            profiles.insert("amount".to_string(), json!(amount));
        }

        JsonUtils::serialize_to_file(&self.fika_server_config_path, fika_server_config)
    }

    fn is_fika_server_config_found(&self) -> bool {
        self.fika_server_config_path.is_file()
    }

    fn wait_for_fika_config_create(&self, timeout: Duration) -> bool {
        let check_interval = Duration::from_millis(500);
        let start_time = Instant::now();

        while !self.is_fika_server_config_found() {
            thread::sleep(check_interval);

            if start_time.elapsed() > timeout {
                return false;
            }
        }

        // Extra sleep time to ensure the file is fully saved
        thread::sleep(Duration::from_secs(1));
        true
    }
}
