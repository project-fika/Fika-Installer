use std::path::{Path, PathBuf};

use crate::fika::fika_installer::FikaInstaller;
use crate::globals::{FikaReleaseLists, Installer};
use crate::logger::Logger;
use crate::ui::page::Page;
use crate::ui::pages::PageFunctions;

impl PageFunctions {
    pub fn update_fika(install_dir: &Path) {
        Logger::log("Updating Fika...");

        if !Installer::fika_core_path(install_dir).is_file() {
            Logger::error_confirm("Fika not found. Please install Fika first.", true);
            return;
        }

        let fika_installer = FikaInstaller::new(install_dir);
        if !fika_installer.install_release_list(FikaReleaseLists::STANDARD_FIKA) {
            Logger::error("Installer failed.");
            return;
        }

        Logger::success_confirm("Fika updated successfully!", true);
    }
}

pub struct UpdateFikaPage {
    install_dir: PathBuf,
}

impl UpdateFikaPage {
    pub fn new(install_dir: &Path) -> Self {
        Self {
            install_dir: install_dir.to_path_buf(),
        }
    }
}

impl Page for UpdateFikaPage {
    fn on_show(&mut self) {
        PageFunctions::update_fika(&self.install_dir);
    }
}
