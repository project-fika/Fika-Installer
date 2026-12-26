use std::path::{Path, PathBuf};
use std::str::FromStr;

use crate::fika::fika_headless::FikaHeadless;
use crate::fika::fika_installer::FikaInstaller;
use crate::globals::{FikaReleaseLists, Installer};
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
    pub fn install_headless(
        install_dir: &Path,
        spt_folder: &Path,
        headless_profile_id: Option<&str>,
        install_method: InstallMethod,
    ) {
        Logger::log("Installing Fika Headless...");

        if Installer::fika_headless_path(install_dir).is_file() {
            Logger::error_confirm("Fika Headless is already installed.", true);
            return;
        }

        let is_spt_installed = SptUtils::is_spt_installed(install_dir);
        let spt_instance = if is_spt_installed {
            SptInstance::new(install_dir)
        } else {
            SptInstance::new(spt_folder)
        };

        let mut fika_headless = FikaHeadless::new(&spt_instance);

        if !fika_headless.is_fika_server_installed() {
            Logger::error_confirm(
                "Fika-Server must be installed before installing Fika-Headless.",
                true,
            );
            return;
        }

        let resolved_profile_id: String = match headless_profile_id {
            None | Some("new") => match fika_headless.create_headless_profile() {
                Some(id) if !id.is_empty() => id,
                _ => {
                    Logger::error_confirm(
                        "An error occurred while creating the headless profile. Please check the SPT Server logs.",
                        true,
                    );
                    return;
                }
            },
            Some(existing) if !existing.is_empty() => existing.to_string(),
            Some(_) => {
                Logger::error_confirm("Headless profile ID unexpectedly null.", true);
                return;
            }
        };

        if !fika_headless.copy_headless_config(&resolved_profile_id, install_dir) {
            Logger::error_confirm("Failed to copy headless profile config.", true);
            return;
        }

        let is_spt_folder_detected = SptUtils::is_spt_folder_detected(install_dir);
        if !is_spt_installed && !is_spt_folder_detected {
            let selected_spt_installer = SptInstaller::new(spt_folder);
            if !selected_spt_installer.install_spt(install_dir, install_method, true) {
                return;
            }
        }

        let spt_installer = SptInstaller::new(install_dir);
        if !spt_installer.install_spt_requirements(install_dir) {
            Logger::error_confirm("Failed to install SPT requirements.", true);
            return;
        }

        let fika_installer = FikaInstaller::new(install_dir);
        if !fika_installer.install_release_list(FikaReleaseLists::HEADLESS_FIKA) {
            return;
        }

        FwUtils::create_firewall_rules(install_dir, false);

        Logger::success_confirm("Fika Headless installed successfully!", true);
    }
}

pub struct InstallFikaHeadlessPage {
    menu_factory: MenuFactory,
    install_dir: PathBuf,
}

impl InstallFikaHeadlessPage {
    pub fn new(menu_factory: MenuFactory, install_dir: &Path) -> Self {
        Self {
            menu_factory,
            install_dir: install_dir.to_path_buf(),
        }
    }
}

impl Page for InstallFikaHeadlessPage {
    fn on_show(&mut self) {
        let mut install_method = InstallMethod::HardCopy;
        let is_spt_installed = SptUtils::is_spt_installed(&self.install_dir);

        let spt_instance = if is_spt_installed {
            SptInstance::new(&self.install_dir)
        } else {
            let mut browse_page = BrowseSptFolderPage::new();
            browse_page.show();

            let Some(selected) = browse_page.result else {
                return;
            };
            SptInstance::new(&selected)
        };

        let spt_profiles = spt_instance.get_headless_profiles();
        let mut profile_menu = self
            .menu_factory
            .create_profile_selection_menu(&spt_profiles);
        let profile_choice = profile_menu.show();

        let headless_profile_id = if profile_choice.id == "createNewHeadlessProfile" {
            None
        } else {
            Some(profile_choice.text)
        };

        if !is_spt_installed {
            let mut install_method_menu = self.menu_factory.create_install_method_menu();
            let method_choice = install_method_menu.show();

            let Ok(parsed) = InstallMethod::from_str(&method_choice.text) else {
                return;
            };
            install_method = parsed;
        }

        PageFunctions::install_headless(
            &self.install_dir,
            &spt_instance.client_path,
            headless_profile_id.as_deref(),
            install_method,
        );
    }
}
