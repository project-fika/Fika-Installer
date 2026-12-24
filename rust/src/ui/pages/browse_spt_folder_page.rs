use std::path::PathBuf;

use crate::spt::spt_utils::SptUtils;
use crate::ui::page::Page;
use crate::utils::con_utils::ConUtils;
use crate::utils::file_utils::FileUtils;

#[derive(Default)]
pub struct BrowseSptFolderPage {
    pub result: Option<PathBuf>,
}

impl BrowseSptFolderPage {
    pub fn new() -> Self {
        Self { result: None }
    }
}

impl Page for BrowseSptFolderPage {
    fn on_show(&mut self) {
        if FileUtils::has_gui_folder_picker() {
            ConUtils::write_confirm(
                "SPT not detected. Press ENTER to browse for your SPT folder.",
                false,
            );
        } else {
            println!("SPT not detected.");
        }

        let selected_folder_path =
            FileUtils::browse_folder("Please select your SPT installation folder.");

        if selected_folder_path.as_os_str().is_empty() {
            return;
        }

        if !SptUtils::is_spt_installed(&selected_folder_path) {
            ConUtils::write_error(
                "The selected folder does not contain a valid SPT installation.",
                true,
            );
            return;
        }

        self.result = Some(selected_folder_path);
    }
}
