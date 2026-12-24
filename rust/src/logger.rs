use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use chrono::Local;

use crate::utils::con_utils::ConUtils;

pub trait LogBackend: Send + Sync {
    fn log(&self, message: &str);
    fn confirm(&self, message: &str, _confirm: bool) {
        self.log(message);
    }
    fn success(&self, message: &str, _confirm: bool);
    fn warning(&self, message: &str);
    fn error(&self, message: &str, _confirm: bool);
}

pub struct FileLogger {
    log_file_path: PathBuf,
}

impl FileLogger {
    pub fn new(log_file_path: PathBuf) -> Self {
        Self { log_file_path }
    }

    fn write_log(&self, message: &str, severity: &str) {
        let timestamp = Local::now().format("%Y-%m-%d %H:%M:%S%.3f");
        let log_entry = format!("{timestamp} [{severity}] {message}\r\n");

        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log_file_path)
        {
            let _ = file.write_all(log_entry.as_bytes());
        }
    }
}

impl LogBackend for FileLogger {
    fn log(&self, message: &str) {
        self.write_log(message, "INFO");
    }

    fn success(&self, message: &str, _confirm: bool) {
        self.log(message);
    }

    fn warning(&self, message: &str) {
        self.write_log(message, "WARN");
    }

    fn error(&self, message: &str, _confirm: bool) {
        self.write_log(message, "ERROR");
    }
}

pub struct PageLogger;

impl PageLogger {
    pub fn new() -> Self {
        Self
    }
}

impl LogBackend for PageLogger {
    fn log(&self, message: &str) {
        println!("{message}");
    }

    fn confirm(&self, message: &str, confirm: bool) {
        ConUtils::write_confirm(message, confirm);
    }

    fn success(&self, message: &str, confirm: bool) {
        ConUtils::write_success(message, confirm);
    }

    fn warning(&self, message: &str) {
        ConUtils::write_warning(message);
    }

    fn error(&self, message: &str, confirm: bool) {
        ConUtils::write_error(message, confirm);
    }
}

static LOGGERS: OnceLock<Mutex<Vec<Box<dyn LogBackend>>>> = OnceLock::new();
static IS_INTERACTIVE: AtomicBool = AtomicBool::new(false);

fn loggers() -> &'static Mutex<Vec<Box<dyn LogBackend>>> {
    LOGGERS.get_or_init(|| Mutex::new(Vec::new()))
}

pub struct Logger;

impl Logger {
    pub fn add_logger(logger: Box<dyn LogBackend>) {
        if let Ok(mut list) = loggers().lock() {
            list.push(logger);
        }
    }

    pub fn set_interactive(is_interactive: bool) {
        IS_INTERACTIVE.store(is_interactive, Ordering::SeqCst);
    }

    pub fn is_interactive() -> bool {
        IS_INTERACTIVE.load(Ordering::SeqCst)
    }

    pub fn log(message: &str) {
        if let Ok(list) = loggers().lock() {
            for logger in list.iter() {
                logger.log(message);
            }
        }
    }

    #[allow(dead_code)]
    pub fn confirm(message: &str) {
        if let Ok(list) = loggers().lock() {
            for logger in list.iter() {
                logger.confirm(message, false);
            }
        }
    }

    #[allow(dead_code)]
    pub fn success(message: &str) {
        Self::success_confirm(message, false);
    }

    pub fn success_confirm(message: &str, confirm: bool) {
        let should_confirm = if Self::is_interactive() {
            confirm
        } else {
            false
        };
        if let Ok(list) = loggers().lock() {
            for logger in list.iter() {
                logger.success(message, should_confirm);
            }
        }
    }

    pub fn warning(message: &str) {
        if let Ok(list) = loggers().lock() {
            for logger in list.iter() {
                logger.warning(message);
            }
        }
    }

    pub fn error(message: &str) {
        Self::error_confirm(message, false);
    }

    pub fn error_confirm(message: &str, confirm: bool) {
        let is_interactive = Self::is_interactive();
        let should_confirm = if is_interactive { confirm } else { false };
        if let Ok(list) = loggers().lock() {
            for logger in list.iter() {
                logger.error(message, should_confirm);
            }
        }

        // non-interactive, exit with error code
        if !is_interactive {
            ConUtils::restore_terminal();
            std::process::exit(1);
        }
    }
}
