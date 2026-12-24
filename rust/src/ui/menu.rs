use crate::ui::menu_choice::{MenuChoice, MenuChoiceResult};
use crate::utils::con_utils::ConUtils;

pub struct Menu {
    pub message: String,
    pub choices: Vec<MenuChoice>,
    pagination_index: usize,
}

impl Menu {
    pub fn new(choices: Vec<MenuChoice>) -> Self {
        Self {
            message: String::new(),
            choices,
            pagination_index: 0,
        }
    }

    pub fn with_message(message: impl Into<String>, choices: Vec<MenuChoice>) -> Self {
        Self {
            message: message.into(),
            choices,
            pagination_index: 0,
        }
    }

    pub fn show(&mut self) -> MenuChoiceResult {
        let mut menu_start_pos = ConUtils::cursor_top();

        loop {
            let paging = self.choices.len() > 9;
            let page_size = if paging { 8 } else { 9 };

            let mut lines_printed: u16 = 0;

            if !self.message.is_empty() {
                println!("{}", self.message);
                println!();
                lines_printed += 2;
            }

            let remaining = self.choices.len().saturating_sub(self.pagination_index);
            let page_choice_count = page_size.min(remaining);
            let next_choice_number = page_choice_count + 1;

            for i in 0..page_choice_count {
                let choice_text = &self.choices[self.pagination_index + i].text;
                println!("[{}] {choice_text}", i + 1);
                lines_printed += 1;
            }

            if paging {
                println!("[{next_choice_number}] Next");
                lines_printed += 1;
            }

            // Account for terminal scroll if printing reached the bottom row
            let current_pos = ConUtils::cursor_top();
            let window_height = ConUtils::window_height();
            if menu_start_pos + lines_printed >= window_height {
                menu_start_pos = current_pos.saturating_sub(lines_printed);
            }

            if let Some(ch) = ConUtils::read_key_char()
                && let Some(digit) = ch.to_digit(10)
            {
                let choice_number = digit as usize;

                if paging && choice_number == next_choice_number {
                    Self::clear_menu(menu_start_pos);
                    self.pagination_index += page_choice_count;
                    if self.pagination_index >= self.choices.len() {
                        self.pagination_index = 0;
                    }
                    continue;
                }

                if choice_number >= 1 && choice_number <= page_choice_count {
                    Self::clear_menu(menu_start_pos);

                    let choice_index = self.pagination_index + choice_number - 1;
                    let choice = &mut self.choices[choice_index];
                    let result = MenuChoiceResult {
                        id: choice.id.clone(),
                        text: choice.text.clone(),
                    };
                    choice.execute();
                    return result;
                }
            }

            Self::clear_menu(menu_start_pos);
        }
    }

    fn clear_menu(menu_start_pos: u16) {
        let current_pos = ConUtils::cursor_top();
        ConUtils::clear_rows(menu_start_pos, current_pos);
    }
}
