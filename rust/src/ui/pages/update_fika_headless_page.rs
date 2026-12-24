use std::path::{Path, PathBuf};

use crate::fika::fika_installer::FikaInstaller;
use crate::globals::{FikaReleaseLists, Installer};
use crate::logger::Logger;
use crate::ui::page::Page;
use crate::ui::pages::PageFunctions;

impl PageFunctions {
    pub fn update_headless(install_dir: &Path) {
        Logger::log("Updating Fika Headless...");

        if !Installer::fika_core_path(install_dir).is_file() {
            Logger::error_confirm("Fika not found. Please install Fika first.", true);
            return;
        }

        let fika_installer = FikaInstaller::new(install_dir);
        if !fika_installer.install_release_list(FikaReleaseLists::HEADLESS_FIKA) {
            Logger::error("Installer failed.");
            return;
        }

        Logger::success_confirm("Fika Headless updated successfully!", true);
    }
}

pub struct UpdateFikaHeadlessPage {
    install_dir: PathBuf,
}

impl UpdateFikaHeadlessPage {
    pub fn new(install_dir: &Path) -> Self {
        Self {
            install_dir: install_dir.to_path_buf(),
        }
    }
}

impl Page for UpdateFikaHeadlessPage {
    fn on_show(&mut self) {
        PageFunctions::update_headless(&self.install_dir);
    }
}
