use std::path::Path;

#[cfg(windows)]
use std::path::PathBuf;

use crate::logger::Logger;

#[cfg(windows)]
use crate::{
    globals::EftConstants,
    spt::spt_utils::SptUtils,
    utils::{
        proc_utils::{ProcUtils, ProcessWindowStyle},
        sec_utils::SecUtils,
    },
};

pub struct FwUtils;

#[cfg(windows)]
struct FirewallRule {
    display_name: &'static str,
    direction: &'static str,
    protocol: &'static str,
    port: &'static str,
    program: PathBuf,
}

#[cfg(windows)]
impl FwUtils {
    const POWERSHELL_CMD: &'static str = "-NoProfile -ExecutionPolicy Bypass -Command";

    fn escape_ps_single_quoted(value: &str) -> String {
        value.replace('\'', "''")
    }

    fn firewall_rules(install_dir: &Path) -> [FirewallRule; 2] {
        let spt_runtime_dir = SptUtils::resolve_spt_runtime_dir(install_dir);
        [
            FirewallRule {
                display_name: "Fika (SPT) - TCP 6969",
                direction: "Inbound",
                protocol: "TCP",
                port: "6969",
                program: SptUtils::resolve_server_exe(&spt_runtime_dir),
            },
            FirewallRule {
                display_name: "Fika (Core) - UDP 25565",
                direction: "Inbound",
                protocol: "UDP",
                port: "25565",
                program: install_dir.join(EftConstants::GAME_EXE_NAME),
            },
        ]
    }

    pub fn firewall_rule_exists(display_name: &str, program: &Path) -> Option<bool> {
        let display_escaped = Self::escape_ps_single_quoted(display_name);
        let program_escaped = Self::escape_ps_single_quoted(&program.to_string_lossy());
        let firewall_cmd = format!(
            "$existingRule = Get-NetFirewallRule -DisplayName '{display_escaped}' -ErrorAction SilentlyContinue | Get-NetFirewallApplicationFilter | Where-Object {{ $_.Program -eq '{program_escaped}' }}; if (-not $existingRule) {{ exit 1 }}"
        );

        let args = format!("{} \"{}\"", Self::POWERSHELL_CMD, firewall_cmd);
        let Some(exit_code) = ProcUtils::execute(
            Path::new("powershell.exe"),
            &args,
            ProcessWindowStyle::Hidden,
            false,
        ) else {
            Logger::error("Error when starting Powershell.");
            return None;
        };

        Some(exit_code == 0)
    }

    pub fn create_firewall_rules(install_dir: &Path, force: bool) -> bool {
        let firewall_rule_set = Self::firewall_rules(install_dir);
        let mut create_required = false;

        Logger::log("Checking existing firewall rules...");

        for rule in &firewall_rule_set {
            if !rule.program.is_file() {
                continue;
            }

            let Some(rule_exists) = Self::firewall_rule_exists(rule.display_name, &rule.program)
            else {
                return false;
            };

            if !rule_exists {
                create_required = true;
                break;
            }
        }

        if create_required || force {
            Logger::log("Creating firewall rules...");

            if SecUtils::is_run_as_admin() {
                Self::create_firewall_rules_elevated(install_dir);
                true
            } else {
                let Ok(exe_path) = std::env::current_exe() else {
                    Logger::error("Failed to determine current executable path.");
                    return false;
                };

                let args = format!("create-firewall-rules \"{}\"", install_dir.display());
                let Some(exit_code) = ProcUtils::execute(
                    &exe_path,
                    &args,
                    ProcessWindowStyle::Minimized,
                    true,
                ) else {
                    Logger::error_confirm(
                        "Failed to start elevated process for firewall rule creation.",
                        true,
                    );
                    return false;
                };

                if exit_code == 0 {
                    Logger::log("Applied firewall rules.");
                    true
                } else {
                    Logger::error(&format!("Elevated process returned exit code {exit_code}."));
                    false
                }
            }
        } else {
            Logger::log("Firewall rules already set.");
            true
        }
    }

    pub fn remove_firewall_rules(install_dir: &Path, force: bool) -> bool {
        let firewall_rule_set = Self::firewall_rules(install_dir);
        let mut remove_required = false;

        Logger::log("Checking existing firewall rules...");

        for rule in &firewall_rule_set {
            let Some(rule_exists) = Self::firewall_rule_exists(rule.display_name, &rule.program)
            else {
                return false;
            };

            if rule_exists {
                remove_required = true;
                break;
            }
        }

        if remove_required || force {
            Logger::log("Removing firewall rules...");

            if SecUtils::is_run_as_admin() {
                Self::remove_firewall_rules_elevated(install_dir);
                true
            } else {
                let Ok(exe_path) = std::env::current_exe() else {
                    Logger::error("Failed to determine current executable path.");
                    return false;
                };

                let args = format!("remove-firewall-rules \"{}\"", install_dir.display());
                let Some(exit_code) = ProcUtils::execute(
                    &exe_path,
                    &args,
                    ProcessWindowStyle::Minimized,
                    true,
                ) else {
                    Logger::error_confirm(
                        "Failed to start elevated process for firewall rule removal.",
                        true,
                    );
                    return false;
                };

                if exit_code == 0 {
                    Logger::log("Firewall rules removed.");
                    true
                } else {
                    Logger::error(&format!("Elevated process returned exit code {exit_code}."));
                    false
                }
            }
        } else {
            Logger::log("Firewall rules not found.");
            true
        }
    }

    fn create_firewall_rule(
        display_name: &str,
        direction: &str,
        protocol: &str,
        port: &str,
        program: &Path,
    ) {
        let display_escaped = Self::escape_ps_single_quoted(display_name);
        let program_escaped = Self::escape_ps_single_quoted(&program.to_string_lossy());
        let firewall_cmd = format!(
            "$existingRule = Get-NetFirewallRule -DisplayName '{display_escaped}' -ErrorAction SilentlyContinue | Get-NetFirewallApplicationFilter | Where-Object {{ $_.Program -eq '{program_escaped}' }}; if (-not $existingRule) {{ New-NetFirewallRule -DisplayName '{display_escaped}' -Direction {direction} -Protocol {protocol} -LocalPort {port} -Program '{program_escaped}' -Action Allow -Enabled True -Profile Any }}"
        );

        let args = format!("{} \"{}\"", Self::POWERSHELL_CMD, firewall_cmd);
        let _ = ProcUtils::execute(
            Path::new("powershell.exe"),
            &args,
            ProcessWindowStyle::Hidden,
            true,
        );
    }

    pub fn create_firewall_rules_elevated(install_dir: &Path) {
        if !SecUtils::is_run_as_admin() {
            Logger::error("Elevated permissions required to create firewall rules.");
            return;
        }

        for rule in &Self::firewall_rules(install_dir) {
            if !rule.program.is_file() {
                continue;
            }

            if Self::firewall_rule_exists(rule.display_name, &rule.program) == Some(true) {
                Logger::log(&format!(
                    "Firewall rule already exists: {}",
                    rule.display_name
                ));
                continue;
            }

            Logger::log(&format!(
                "Creating firewall rule: {} {} {} {} {}",
                rule.display_name,
                rule.direction,
                rule.protocol,
                rule.port,
                rule.program.display()
            ));

            Self::create_firewall_rule(
                rule.display_name,
                rule.direction,
                rule.protocol,
                rule.port,
                &rule.program,
            );
        }
    }

    fn remove_firewall_rule(display_name: &str, program: &Path) {
        let display_escaped = Self::escape_ps_single_quoted(display_name);
        let program_escaped = Self::escape_ps_single_quoted(&program.to_string_lossy());
        let firewall_cmd = format!(
            "Get-NetFirewallRule -DisplayName '{display_escaped}' -ErrorAction SilentlyContinue | Get-NetFirewallApplicationFilter | Where-Object {{ $_.Program -eq '{program_escaped}' }} | Remove-NetFirewallRule -ErrorAction SilentlyContinue"
        );

        let args = format!("{} \"{}\"", Self::POWERSHELL_CMD, firewall_cmd);
        let _ = ProcUtils::execute(
            Path::new("powershell.exe"),
            &args,
            ProcessWindowStyle::Hidden,
            true,
        );
    }

    pub fn remove_firewall_rules_elevated(install_dir: &Path) {
        if !SecUtils::is_run_as_admin() {
            Logger::error("Elevated permissions required to remove firewall rules.");
            return;
        }

        for rule in &Self::firewall_rules(install_dir) {
            if rule.program.is_file() {
                Logger::log(&format!(
                    "Removing firewall rule: {} {} {} {} {}",
                    rule.display_name,
                    rule.direction,
                    rule.protocol,
                    rule.port,
                    rule.program.display()
                ));

                Self::remove_firewall_rule(rule.display_name, &rule.program);
            }
        }
    }
}

#[cfg(not(windows))]
impl FwUtils {
    pub fn create_firewall_rules(_install_dir: &Path, _force: bool) -> bool {
        Logger::log("Skipping Windows firewall rule configuration on Linux.");
        true
    }

    pub fn remove_firewall_rules(_install_dir: &Path, _force: bool) -> bool {
        Logger::log("Skipping Windows firewall rule removal on Linux.");
        true
    }

    pub fn create_firewall_rules_elevated(_install_dir: &Path) {
        Logger::log("Skipping Windows firewall rule configuration on Linux.");
    }

    pub fn remove_firewall_rules_elevated(_install_dir: &Path) {
        Logger::log("Skipping Windows firewall rule removal on Linux.");
    }
}
