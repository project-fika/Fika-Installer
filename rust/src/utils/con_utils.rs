use std::io::{self, Write};

use crossterm::cursor::{self, MoveTo};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::execute;
use crossterm::style::{Color, ResetColor, SetBackgroundColor, SetForegroundColor};
use crossterm::terminal::{self, Clear, ClearType, SetTitle};

pub struct ConUtils;

impl ConUtils {
    pub fn set_title(title: &str) {
        let _ = execute!(io::stdout(), SetTitle(title));
    }

    pub fn set_cursor_visible(visible: bool) {
        if visible {
            let _ = execute!(io::stdout(), cursor::Show);
        } else {
            let _ = execute!(io::stdout(), cursor::Hide);
        }
    }

    pub fn restore_terminal() {
        let _ = terminal::disable_raw_mode();
        let _ = execute!(io::stdout(), ResetColor, cursor::Show);
    }

    pub fn cursor_top() -> u16 {
        cursor::position().map(|(_, row)| row).unwrap_or(0)
    }

    pub fn window_width() -> u16 {
        terminal::size().map(|(cols, _)| cols).unwrap_or(80)
    }

    pub fn window_height() -> u16 {
        terminal::size().map(|(_, rows)| rows).unwrap_or(25)
    }

    pub fn set_cursor_position(col: u16, row: u16) {
        let _ = execute!(io::stdout(), MoveTo(col, row));
    }

    pub fn clear_rows(from_row: u16, to_row: u16) {
        let mut stdout = io::stdout();
        let start = from_row.min(to_row);
        let end = from_row.max(to_row);
        for row in (start..=end).rev() {
            let _ = execute!(stdout, MoveTo(0, row), Clear(ClearType::CurrentLine));
        }
        let _ = execute!(stdout, MoveTo(0, start));
        let _ = stdout.flush();
    }

    pub fn set_colors(fg: Color, bg: Color) {
        let _ = execute!(
            io::stdout(),
            SetForegroundColor(fg),
            SetBackgroundColor(bg)
        );
    }

    pub fn reset_color() {
        let _ = execute!(io::stdout(), ResetColor);
    }

    pub fn write_success(message: &str, confirm: bool) {
        let _ = execute!(io::stdout(), SetForegroundColor(Color::Green));

        if confirm {
            Self::write_confirm(message, true);
        } else {
            println!("{message}");
        }

        Self::reset_color();
    }

    pub fn write_error(message: &str, confirm: bool) {
        let _ = execute!(io::stdout(), SetForegroundColor(Color::Red));

        if confirm {
            Self::write_confirm(message, true);
        } else {
            println!("{message}");
        }

        Self::reset_color();
    }

    pub fn write_warning(message: &str) {
        let _ = execute!(io::stdout(), SetForegroundColor(Color::Yellow));
        println!("{message}");
        Self::reset_color();
    }

    pub fn write_confirm(message: &str, confirm_message: bool) {
        println!("{message}");

        if confirm_message {
            println!();
            println!("Press any key to continue.");
        }

        let _ = Self::read_key();
    }

    #[allow(dead_code)]
    pub fn write_current_line(message: &str) {
        let top = Self::cursor_top();
        Self::set_cursor_position(0, top);
        print!("{message}");
        let _ = io::stdout().flush();
    }

    pub fn read_key() -> Option<KeyEvent> {
        let raw_enabled = terminal::enable_raw_mode().is_ok();
        let result = loop {
            match event::read() {
                Ok(Event::Key(key_event)) if key_event.kind == KeyEventKind::Press => {
                    if key_event.modifiers.contains(KeyModifiers::CONTROL)
                        && matches!(key_event.code, KeyCode::Char('c') | KeyCode::Char('C'))
                    {
                        if raw_enabled {
                            let _ = terminal::disable_raw_mode();
                        }
                        Self::restore_terminal();
                        std::process::exit(130);
                    }
                    break Some(key_event);
                }
                Ok(_) => continue,
                Err(_) => break None,
            }
        };
        if raw_enabled {
            let _ = terminal::disable_raw_mode();
        }
        result
    }

    pub fn read_key_char() -> Option<char> {
        Self::read_key().and_then(|key| match key.code {
            KeyCode::Char(c) => Some(c),
            _ => None,
        })
    }
}
