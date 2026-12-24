use std::path::{Path, PathBuf};

use crate::fika::fika_installer::FikaInstaller;
use crate::globals::{FikaReleaseLists, Installer};
use crate::logger::Logger;
use crate::spt::spt_installer::SptInstaller;
use crate::spt::spt_utils::SptUtils;
use crate::ui::page::Page;
use crate::ui::pages::PageFunctions;
use crate::utils::fw_utils::FwUtils;

impl PageFunctions {
    pub fn install_fika(install_dir: &Path) {
        Logger::log("Installing Fika...");

        if Installer::fika_core_path(install_dir).is_file() {
            Logger::error_confirm("Fika is already installed.", true);
            return;
        }

        let is_spt_installed = SptUtils::is_spt_installed(install_dir);
        let is_spt_folder_detected = SptUtils::is_spt_folder_detected(install_dir);

        if !is_spt_installed && !is_spt_folder_detected {
            Logger::error_confirm(
                "SPT not found. Please place Fika-Installer inside your SPT directory.",
                true,
            );
            return;
        }

        let spt_installer = SptInstaller::new(install_dir);
        if !spt_installer.install_spt_requirements(install_dir) {
            Logger::error_confirm("Failed to install SPT requirements.", true);
            return;
        }

        let fika_installer = FikaInstaller::new(install_dir);
        if !fika_installer.install_release_list(FikaReleaseLists::STANDARD_FIKA) {
            Logger::error("Installer failed.");
            return;
        }

        FwUtils::create_firewall_rules(install_dir, false);

        Logger::success_confirm("Fika installed successfully!", true);
    }
}

pub struct InstallFikaPage {
    install_dir: PathBuf,
}

impl InstallFikaPage {
    pub fn new(install_dir: &Path) -> Self {
        Self {
            install_dir: install_dir.to_path_buf(),
        }
    }
}

impl Page for InstallFikaPage {
    fn on_show(&mut self) {
        PageFunctions::install_fika(&self.install_dir);
    }
}
