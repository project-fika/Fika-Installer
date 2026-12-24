use std::path::{Path, PathBuf};

use crate::logger::Logger;
use crate::ui::page::Page;
use crate::ui::pages::PageFunctions;
use crate::utils::fw_utils::FwUtils;

impl PageFunctions {
    pub fn create_firewall_rules(install_dir: &Path) {
        Logger::log("Creating firewall rules...");

        if !FwUtils::create_firewall_rules(install_dir, false) {
            Logger::error_confirm("An error occurred when creating firewall rules.", true);
            return;
        }

        Logger::success_confirm("Firewall rules created successfully.", true);
    }
}

pub struct AddFirewallRulesPage {
    #[allow(dead_code)]
    install_dir: PathBuf,
}

impl AddFirewallRulesPage {
    #[allow(dead_code)]
    pub fn new(install_dir: &Path) -> Self {
        Self {
            install_dir: install_dir.to_path_buf(),
        }
    }
}

impl Page for AddFirewallRulesPage {
    fn on_show(&mut self) {
        PageFunctions::create_firewall_rules(&self.install_dir);
    }
}
