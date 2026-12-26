use std::io::{self, Write};

use crate::logger::Logger;
use crate::utils::con_utils::ConUtils;

pub struct ProgressBar {
    message: String,
    bar_width: usize,
    message_cursor_top_pos: u16,
    progress_bar_cursor_top_pos: u16,
    is_disposed: bool,
}

impl ProgressBar {
    pub fn new(message: &str, bar_width: usize) -> Self {
        let initial_top = ConUtils::cursor_top();
        println!("{message}");
        let bar_top = ConUtils::cursor_top();
        let msg_top = if bar_top > initial_top {
            initial_top
        } else {
            bar_top.saturating_sub(1)
        };

        let pb = Self {
            message: message.to_string(),
            bar_width,
            message_cursor_top_pos: msg_top,
            progress_bar_cursor_top_pos: bar_top,
            is_disposed: false,
        };
        pb.draw(0.0);
        pb
    }

    pub fn draw(&self, ratio: f64) {
        let clamped = ratio.clamp(0.0, 1.0);
        let completed_width = ((clamped * self.bar_width as f64).round() as usize).min(self.bar_width);
        let bar_progress = "#".repeat(completed_width);
        let bar_remaining = "-".repeat(self.bar_width - completed_width);
        let percent = (clamped * 100.0).round() as usize;

        print!("\r[{bar_progress}{bar_remaining}] {percent}%");
        let _ = io::stdout().flush();
    }

    pub fn draw_with_message(&mut self, message: &str, ratio: f64) {
        if !Logger::is_interactive() {
            return;
        }

        let console_width = ConUtils::window_width() as usize;
        let max_len = console_width.saturating_sub(1);

        let truncated: String = if max_len > 0 && message.chars().count() >= console_width {
            message.chars().take(max_len).collect()
        } else {
            message.to_string()
        };

        let old_len = self.message.len();
        let new_len = truncated.len();
        if old_len > new_len {
            self.erase(new_len, self.message_cursor_top_pos, old_len - new_len);
        }

        ConUtils::set_cursor_position(0, self.message_cursor_top_pos);
        print!("{truncated}");

        ConUtils::set_cursor_position(0, self.progress_bar_cursor_top_pos);
        self.message = truncated;
        self.draw(ratio);
    }

    fn erase(&self, left: usize, top: u16, length: usize) {
        if !Logger::is_interactive() {
            return;
        }

        let console_width = ConUtils::window_width() as usize;
        if left >= console_width {
            return;
        }

        let clamped_len = length.min(console_width - left);
        ConUtils::set_cursor_position(left as u16, top);
        print!("{}", " ".repeat(clamped_len));
        let _ = io::stdout().flush();
        let cur_top = ConUtils::cursor_top();
        ConUtils::set_cursor_position(0, cur_top);
    }

    pub fn dispose(&mut self) {
        if self.is_disposed {
            return;
        }

        self.erase(0, self.message_cursor_top_pos, self.message.len());

        let bar_total_len = self.message.len() + (self.bar_width + 2) + 5;
        self.erase(0, self.progress_bar_cursor_top_pos, bar_total_len);

        if Logger::is_interactive() {
            ConUtils::set_cursor_position(0, self.message_cursor_top_pos);
        }

        self.is_disposed = true;
    }
}

impl Drop for ProgressBar {
    fn drop(&mut self) {
        self.dispose();
    }
}
