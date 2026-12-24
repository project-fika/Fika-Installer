mod cli;
mod fika;
mod github;
mod globals;
mod logger;
mod models;
mod spt;
mod ui;
mod utils;

use crate::cli::Cli;
use crate::globals::Installer;
use crate::logger::{FileLogger, Logger, PageLogger};
use crate::ui::header::Header;
use crate::ui::menu_factory::MenuFactory;
use crate::utils::con_utils::ConUtils;

/// Preload `winhttp.dll` explicitly from `System32` so Windows never loads BepInEx's
/// doorstop `winhttp.dll` from the SPT working directory.
#[cfg(windows)]
fn preload_system_winhttp() {
    use windows::Win32::System::LibraryLoader::{
        LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
    };
    use windows::core::w;

    unsafe {
        let _ = LoadLibraryExW(w!("winhttp.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32);
    }
}

fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        ConUtils::restore_terminal();
        default_hook(info);
    }));
}

fn main() {
    #[cfg(windows)]
    preload_system_winhttp();

    install_panic_hook();

    let log_file_path = Installer::current_dir().join("fika-installer.log");

    Logger::add_logger(Box::new(FileLogger::new(log_file_path)));
    Logger::add_logger(Box::new(PageLogger::new()));

    let args: Vec<String> = std::env::args().skip(1).collect();

    if !args.is_empty() {
        Logger::set_interactive(false);
        Cli::parse(&args);
    } else {
        Logger::set_interactive(true);
        init_ui();
    }
}

fn init_ui() -> ! {
    ConUtils::set_title(Installer::VERSION_STRING);
    ConUtils::set_cursor_visible(false);

    Header::show();

    let menu_factory = MenuFactory::new(Installer::current_dir());

    loop {
        let mut main_menu = menu_factory.create_main_menu();
        main_menu.show();
    }
}
