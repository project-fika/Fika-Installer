use std::path::{Path, PathBuf};
use std::str::FromStr;

use serde_json::json;

use crate::fika::fika_installer::FikaInstaller;
use crate::globals::FikaReleaseLists;
use crate::logger::Logger;
use crate::models::enums::install_method::InstallMethod;
use crate::spt::spt_installer::SptInstaller;
use crate::spt::spt_instance::SptInstance;
use crate::spt::spt_utils::SptUtils;
use crate::ui::menu_factory::MenuFactory;
use crate::ui::page::Page;
use crate::ui::pages::PageFunctions;
use crate::ui::pages::browse_spt_folder_page::BrowseSptFolderPage;
use crate::utils::fw_utils::FwUtils;

impl PageFunctions {
    pub fn install_fika_current_dir(
        install_dir: &Path,
        spt_folder: &Path,
        install_method: InstallMethod,
    ) {
        Logger::log("Installing Fika in current folder...");

        let is_spt_installed = SptUtils::is_spt_installed(install_dir);
        let is_spt_folder_detected = SptUtils::is_spt_folder_detected(install_dir);

        if !is_spt_installed && !is_spt_folder_detected {
            let selected_spt_installer = SptInstaller::new(spt_folder);
            if !selected_spt_installer.install_spt(install_dir, install_method, false) {
                return;
            }
        }

        let spt_instance = SptInstance::new(install_dir);
        if let Some(mut launcher_config) = spt_instance.get_launcher_config() {
            if let Some(obj) = launcher_config.as_object_mut() {
                obj.insert("IsDevMode".to_string(), json!(true));
                obj.insert(
                    "GamePath".to_string(),
                    json!(install_dir.to_string_lossy().as_ref()),
                );
                if let Some(server_obj) = obj.get_mut("Server").and_then(|s| s.as_object_mut()) {
                    server_obj.insert("Url".to_string(), json!("https://127.0.0.1:6969"));
                }
            }
            spt_instance.set_launcher_config(&launcher_config);
        }

        let spt_installer = SptInstaller::new(install_dir);
        if !spt_installer.install_spt_requirements(install_dir) {
            Logger::error_confirm("Failed to install SPT requirements.", true);
            return;
        }

        let fika_installer = FikaInstaller::new(install_dir);
        if !fika_installer.install_release_list(FikaReleaseLists::STANDARD_FIKA) {
            return;
        }

        FwUtils::create_firewall_rules(install_dir, false);

        Logger::success_confirm("Fika installed successfully!", true);
    }
}

pub struct InstallFikaCurrentDirPage {
    menu_factory: MenuFactory,
    install_dir: PathBuf,
}

impl InstallFikaCurrentDirPage {
    pub fn new(menu_factory: MenuFactory, install_dir: &Path) -> Self {
        Self {
            menu_factory,
            install_dir: install_dir.to_path_buf(),
        }
    }
}

impl Page for InstallFikaCurrentDirPage {
    fn on_show(&mut self) {
        let spt_folder: PathBuf;
        let mut install_method = InstallMethod::HardCopy;

        let is_spt_installed = SptUtils::is_spt_installed(&self.install_dir);
        if is_spt_installed {
            spt_folder = self.install_dir.clone();
        } else {
            let mut browse_page = BrowseSptFolderPage::new();
            browse_page.show();

            let Some(selected) = browse_page.result else {
                return;
            };
            spt_folder = selected;

            let mut install_method_menu = self.menu_factory.create_install_method_menu();
            let choice = install_method_menu.show();

            let Ok(parsed) = InstallMethod::from_str(&choice.text) else {
                return;
            };
            install_method = parsed;
        }

        PageFunctions::install_fika_current_dir(&self.install_dir, &spt_folder, install_method);
    }
}
