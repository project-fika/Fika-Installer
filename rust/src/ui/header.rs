use crossterm::style::Color;

use crate::globals::Installer;
use crate::utils::con_utils::ConUtils;

pub struct Header;

impl Header {
    pub fn show() {
        let version_string = Installer::VERSION_STRING;
        let margin = 5usize;
        let header_background_length = version_string.len() + margin * 2;

        let header_background = " ".repeat(header_background_length);
        let header_text_spacer = " ".repeat(margin);
        let header_text = format!("{header_text_spacer}{version_string}{header_text_spacer}");

        for line in [&header_background, &header_text, &header_background] {
            ConUtils::set_colors(Color::White, Color::Blue);
            print!("{line}");
            ConUtils::reset_color();
            println!();
        }

        println!();
        ConUtils::reset_color();
    }
}
