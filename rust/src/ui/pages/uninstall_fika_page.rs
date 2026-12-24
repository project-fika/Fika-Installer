use std::path::{Path, PathBuf};

use serde_json::json;

use crate::fika::fika_installer::FikaInstaller;
use crate::logger::Logger;
use crate::spt::spt_instance::SptInstance;
use crate::ui::menu_factory::MenuFactory;
use crate::ui::page::Page;
use crate::ui::pages::PageFunctions;
use crate::utils::fw_utils::FwUtils;

impl PageFunctions {
    pub fn uninstall_fika(install_dir: &Path) {
        Logger::log("Uninstalling Fika...");

        let fika_installer = FikaInstaller::new(install_dir);
        if !fika_installer.uninstall_fika() {
            Logger::error_confirm("An error occurred during uninstallation.", true);
            return;
        }

        FwUtils::remove_firewall_rules(install_dir, false);

        let spt_instance = SptInstance::new(install_dir);
        if let Some(mut launcher_config) = spt_instance.get_launcher_config() {
            if let Some(obj) = launcher_config.as_object_mut() {
                obj.insert("IsDevMode".to_string(), json!(false));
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

        Logger::success_confirm("Fika uninstalled successfully!", true);
    }
}

pub struct UninstallFikaPage {
    menu_factory: MenuFactory,
    install_dir: PathBuf,
}

impl UninstallFikaPage {
    pub fn new(menu_factory: MenuFactory, install_dir: &Path) -> Self {
        Self {
            menu_factory,
            install_dir: install_dir.to_path_buf(),
        }
    }
}

impl Page for UninstallFikaPage {
    fn on_show(&mut self) {
        let mut confirm_menu = self.menu_factory.create_confirm_uninstall_fika_menu();
        let selected_choice = confirm_menu.show();

        if selected_choice.text == "Yes" {
            PageFunctions::uninstall_fika(&self.install_dir);
        }
    }
}
