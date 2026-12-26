use std::path::{Path, PathBuf};

use crate::globals::Installer;
use crate::models::enums::install_method::InstallMethod;
use crate::models::spt::spt_profile::SptProfile;
use crate::ui::menu::Menu;
use crate::ui::menu_choice::MenuChoice;
#[cfg(windows)]
use crate::ui::pages::add_firewall_rules_page::AddFirewallRulesPage;
use crate::ui::pages::install_fika_current_dir_page::InstallFikaCurrentDirPage;
use crate::ui::pages::install_fika_headless_page::InstallFikaHeadlessPage;
use crate::ui::pages::install_fika_page::InstallFikaPage;
use crate::ui::pages::uninstall_fika_page::UninstallFikaPage;
use crate::ui::pages::update_fika_headless_page::UpdateFikaHeadlessPage;
use crate::ui::pages::update_fika_page::UpdateFikaPage;

#[derive(Clone)]
pub struct MenuFactory {
    install_dir: PathBuf,
}

impl MenuFactory {
    pub fn new(install_dir: &Path) -> Self {
        Self {
            install_dir: install_dir.to_path_buf(),
        }
    }

    pub fn create_main_menu(&self) -> Menu {
        let mut choices: Vec<MenuChoice> = Vec::new();
        let fika_detected = Installer::fika_core_path(&self.install_dir).is_file();

        if fika_detected {
            choices.push(MenuChoice::with_page(
                "Update Fika",
                UpdateFikaPage::new(&self.install_dir),
            ));
            choices.push(MenuChoice::with_page(
                "Uninstall Fika",
                UninstallFikaPage::new(self.clone(), &self.install_dir),
            ));
        } else {
            choices.push(MenuChoice::with_page(
                "Install Fika",
                InstallFikaPage::new(&self.install_dir),
            ));
        }

        let factory_clone = self.clone();
        choices.push(MenuChoice::with_action("Advanced Options", move || {
            let mut adv_menu = factory_clone.create_advanced_options_menu();
            adv_menu.show();
        }));

        Menu::new(choices)
    }

    pub fn create_advanced_options_menu(&self) -> Menu {
        let mut choices: Vec<MenuChoice> = Vec::new();

        let fika_headless_detected = Installer::fika_headless_path(&self.install_dir).is_file();
        if fika_headless_detected {
            choices.push(MenuChoice::with_page(
                "Update Fika Headless",
                UpdateFikaHeadlessPage::new(&self.install_dir),
            ));
        } else {
            choices.push(MenuChoice::with_page(
                "Install Fika Headless",
                InstallFikaHeadlessPage::new(self.clone(), &self.install_dir),
            ));
        }

        let fika_core_detected = Installer::fika_core_path(&self.install_dir).is_file();
        if !fika_core_detected {
            choices.push(MenuChoice::with_page(
                "Install Fika in current folder",
                InstallFikaCurrentDirPage::new(self.clone(), &self.install_dir),
            ));
        }

        #[cfg(windows)]
        {
            choices.push(MenuChoice::with_page(
                "Add firewall rules for Fika",
                AddFirewallRulesPage::new(&self.install_dir),
            ));
        }

        choices.push(MenuChoice::with_action("Back", || {}));

        Menu::new(choices)
    }

    pub fn create_profile_selection_menu(&self, spt_profiles: &[SptProfile]) -> Menu {
        let mut choices: Vec<MenuChoice> = spt_profiles
            .iter()
            .map(|profile| MenuChoice::plain(&profile.profile_id))
            .collect();

        choices.push(MenuChoice::with_id(
            "Create a new headless profile",
            "createNewHeadlessProfile",
        ));

        Menu::with_message(
            "Please choose the headless profile to use for your headless client:",
            choices,
        )
    }

    pub fn create_install_method_menu(&self) -> Menu {
        let choices: Vec<MenuChoice> = InstallMethod::ALL
            .iter()
            .map(|method| MenuChoice::plain(method.as_str()))
            .collect();

        Menu::with_message(
            "Please choose your installation method. This will determine how the SPT folder will be copied.",
            choices,
        )
    }

    pub fn create_confirm_uninstall_fika_menu(&self) -> Menu {
        let choices = vec![MenuChoice::plain("Yes"), MenuChoice::plain("No")];
        Menu::with_message(
            "Are you sure you want to uninstall Fika? Your Fika settings will be lost.",
            choices,
        )
    }
}
