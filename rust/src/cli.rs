use std::path::{Path, PathBuf};
use std::str::FromStr;

use crate::globals::Installer;
use crate::logger::Logger;
use crate::models::enums::install_method::InstallMethod;
use crate::ui::pages::PageFunctions;
use crate::utils::file_utils::FileUtils;
use crate::utils::fw_utils::FwUtils;

pub struct Cli;

impl Cli {
    fn print_help(message: Option<&str>) -> ! {
        if let Some(msg) = message {
            Logger::log(msg);
        }

        println!("Fika Installer CLI");
        println!();
        println!("Supported arguments:");
        println!("  install fika [--path <spt_path>] [--method <HardCopy> <Symlink>]");
        println!(
            "  install headless [--path <spt_path>] [--method <HardCopy> <Symlink>] [--profileId <headless_profile_id>]"
        );
        println!("  update fika");
        println!("  update headless");
        println!("  uninstall");
        println!();
        println!("Optional arguments:");
        println!(
            "  --path is the EFT/SPT folder path to copy the files from to create a duplicate instance."
        );
        println!(
            "  --method is the install method (HardCopy or Symlink). Only works if -path is defined."
        );
        println!(
            "  --profileId is the headless profile id. If not specified, a new headless profile will be created."
        );

        if let Some(msg) = message {
            println!();
            println!("{msg}");
            std::process::exit(1);
        }

        std::process::exit(0);
    }

    pub fn parse(args: &[String]) -> ! {
        let cmd = args[0].to_ascii_lowercase();

        match cmd.as_str() {
            "install" => {
                if args.len() < 2 {
                    Self::print_help(Some(
                        "Install command requires argument. Supported arguments: fika, headless",
                    ));
                }

                let current_dir = Installer::current_dir();
                let mut spt_folder: PathBuf = current_dir.to_path_buf();
                let mut install_method = InstallMethod::HardCopy;
                let mut headless_profile_id: Option<String> = None;

                let mut i = 0usize;
                while i < args.len() {
                    let param = args[i].to_ascii_lowercase();
                    let param_value = args.get(i + 1).map(String::as_str);

                    match param.as_str() {
                        "--path" => {
                            if let Some(val) = param_value {
                                let p = PathBuf::from(val);
                                if p.is_dir() {
                                    spt_folder = p;
                                }
                            }
                            i += 1;
                        }
                        "--method" => {
                            if let Some(val) = param_value {
                                match InstallMethod::from_str(val) {
                                    Ok(parsed) => install_method = parsed,
                                    Err(()) => {
                                        Logger::error(
                                            "Invalid install method argument. Supported arguments: HardCopy, Symlink",
                                        );
                                    }
                                }
                            }
                            i += 1;
                        }
                        "--profileid" => {
                            if let Some(val) = param_value
                                && val.len() == 24
                            {
                                headless_profile_id = Some(val.to_string());
                            }
                            i += 1;
                        }
                        _ => {}
                    }

                    i += 1;
                }

                match args[1].to_ascii_lowercase().as_str() {
                    "fika" => {
                        if current_dir == spt_folder.as_path() {
                            PageFunctions::install_fika(current_dir);
                        } else {
                            PageFunctions::install_fika_current_dir(
                                current_dir,
                                &spt_folder,
                                install_method,
                            );
                        }
                    }
                    "headless" => {
                        PageFunctions::install_headless(
                            current_dir,
                            &spt_folder,
                            headless_profile_id.as_deref(),
                            install_method,
                        );
                    }
                    _ => {
                        Self::print_help(Some(
                            "Invalid install argument. Supported arguments: fika, headless",
                        ));
                    }
                }
            }

            "update" => {
                if args.len() < 2 {
                    Self::print_help(Some(
                        "Update command requires argument. Supported arguments: fika, headless",
                    ));
                }

                let current_dir = Installer::current_dir();
                match args[1].to_ascii_lowercase().as_str() {
                    "fika" => PageFunctions::update_fika(current_dir),
                    "headless" => PageFunctions::update_headless(current_dir),
                    _ => {
                        Self::print_help(Some(
                            "Update command requires argument. Supported arguments: fika, headless",
                        ));
                    }
                }
            }

            "uninstall" => {
                PageFunctions::uninstall_fika(Installer::current_dir());
            }

            // internal use only
            "create-firewall-rules" => {
                let target_dir = args
                    .get(1)
                    .map(Path::new)
                    .unwrap_or_else(|| Installer::current_dir());
                FwUtils::create_firewall_rules_elevated(target_dir);
            }

            "remove-firewall-rules" => {
                let target_dir = args
                    .get(1)
                    .map(Path::new)
                    .unwrap_or_else(|| Installer::current_dir());
                FwUtils::remove_firewall_rules_elevated(target_dir);
            }

            "create-symlink" => {
                if args.len() < 3 {
                    Self::print_help(Some(
                        "create-symlink command requires fromPath and toPath arguments.",
                    ));
                }

                if !FileUtils::create_folder_symlink_elevated(
                    Path::new(&args[1]),
                    Path::new(&args[2]),
                ) {
                    std::process::exit(1);
                }
            }

            "create-symlink-dir-contents" => {
                if args.len() < 3 {
                    Self::print_help(Some(
                        "create-symlink-dir-contents command requires fromDir and toDir arguments.",
                    ));
                }

                let excludes: Vec<&str> = args[3..].iter().map(String::as_str).collect();
                if !FileUtils::symlink_children_except_elevated(
                    Path::new(&args[1]),
                    Path::new(&args[2]),
                    &excludes,
                ) {
                    std::process::exit(1);
                }
            }

            "help" | "--help" | "-h" => {
                Self::print_help(None);
            }

            _ => {
                Self::print_help(Some(&format!("Unknown command-line argument: {}", args[0])));
            }
        }

        std::process::exit(0);
    }
}
