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
    protocol: i32,
    protocol_name: &'static str,
    port: &'static str,
    program: PathBuf,
}

#[cfg(windows)]
struct ComGuard(bool);

#[cfg(windows)]
impl ComGuard {
    unsafe fn init() -> Self {
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        Self(hr.is_ok())
    }
}

#[cfg(windows)]
impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe { windows::Win32::System::Com::CoUninitialize() };
        }
    }
}

#[cfg(windows)]
impl FwUtils {
    fn firewall_rules(install_dir: &Path) -> [FirewallRule; 2] {
        use windows::Win32::NetworkManagement::WindowsFirewall::{
            NET_FW_IP_PROTOCOL_TCP, NET_FW_IP_PROTOCOL_UDP,
        };

        let spt_runtime_dir = SptUtils::resolve_spt_runtime_dir(install_dir);
        [
            FirewallRule {
                display_name: "Fika (SPT) - TCP 6969",
                protocol: NET_FW_IP_PROTOCOL_TCP.0,
                protocol_name: "TCP",
                port: "6969",
                program: SptUtils::resolve_server_exe(&spt_runtime_dir),
            },
            FirewallRule {
                display_name: "Fika (Core) - UDP 25565",
                protocol: NET_FW_IP_PROTOCOL_UDP.0,
                protocol_name: "UDP",
                port: "25565",
                program: install_dir.join(EftConstants::GAME_EXE_NAME),
            },
        ]
    }

    fn open_firewall_rules() -> Result<
        windows::Win32::NetworkManagement::WindowsFirewall::INetFwRules,
        String,
    > {
        use windows::Win32::NetworkManagement::WindowsFirewall::{INetFwPolicy2, NetFwPolicy2};
        use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};

        unsafe {
            let policy: INetFwPolicy2 =
                CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER)
                    .map_err(|e| format!("Failed to initialize Windows Firewall COM policy: {e}"))?;
            policy
                .Rules()
                .map_err(|e| format!("Failed to access Windows Firewall rules: {e}"))
        }
    }

    fn rule_exists_in(
        rules: &windows::Win32::NetworkManagement::WindowsFirewall::INetFwRules,
        display_name: &str,
        program: &Path,
    ) -> Result<bool, String> {
        use windows::Win32::NetworkManagement::WindowsFirewall::INetFwRule;
        use windows::Win32::System::Ole::IEnumVARIANT;
        use windows::Win32::System::Variant::{VARIANT, VT_DISPATCH, VT_UNKNOWN};
        use windows::core::Interface;

        let target_program = program.to_string_lossy();

        unsafe {
            let enum_unk = rules
                ._NewEnum()
                .map_err(|e| format!("Failed to enumerate firewall rules: {e}"))?;
            let enum_var: IEnumVARIANT = enum_unk
                .cast()
                .map_err(|e| format!("Failed to cast firewall rule enumerator: {e}"))?;

            loop {
                let mut fetched: u32 = 0;
                let mut item = [VARIANT::default()];
                let hr = enum_var.Next(&mut item, &mut fetched);
                if hr.is_err() || fetched == 0 {
                    break;
                }

                let var = &item[0];
                let inner = &var.Anonymous.Anonymous;
                let rule_opt: Option<INetFwRule> = if inner.vt == VT_DISPATCH {
                    inner
                        .Anonymous
                        .pdispVal
                        .as_ref()
                        .and_then(|disp| disp.cast().ok())
                } else if inner.vt == VT_UNKNOWN {
                    inner
                        .Anonymous
                        .punkVal
                        .as_ref()
                        .and_then(|unk| unk.cast().ok())
                } else {
                    None
                };

                if let Some(rule) = rule_opt {
                    let name_matches = rule
                        .Name()
                        .map(|n| n.to_string().eq_ignore_ascii_case(display_name))
                        .unwrap_or(false);
                    if !name_matches {
                        continue;
                    }

                    let program_matches = rule
                        .ApplicationName()
                        .map(|p| p.to_string().eq_ignore_ascii_case(target_program.as_ref()))
                        .unwrap_or(false);
                    if program_matches {
                        return Ok(true);
                    }
                }
            }
        }

        Ok(false)
    }

    pub fn firewall_rule_exists(display_name: &str, program: &Path) -> Option<bool> {
        let _com = unsafe { ComGuard::init() };
        let rules = match Self::open_firewall_rules() {
            Ok(r) => r,
            Err(err) => {
                Logger::error(&err);
                return None;
            }
        };

        match Self::rule_exists_in(&rules, display_name, program) {
            Ok(exists) => Some(exists),
            Err(err) => {
                Logger::error(&err);
                None
            }
        }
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
            if !rule.program.is_file() {
                continue;
            }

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

    fn add_firewall_rule(
        rules: &windows::Win32::NetworkManagement::WindowsFirewall::INetFwRules,
        rule_def: &FirewallRule,
    ) -> Result<(), String> {
        use windows::Win32::Foundation::VARIANT_TRUE;
        use windows::Win32::NetworkManagement::WindowsFirewall::{
            INetFwRule, NET_FW_ACTION_ALLOW, NET_FW_PROFILE2_ALL, NET_FW_RULE_DIR_IN, NetFwRule,
        };
        use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
        use windows::core::BSTR;

        unsafe {
            let rule: INetFwRule = CoCreateInstance(&NetFwRule, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| format!("Failed to create INetFwRule instance: {e}"))?;

            rule.SetName(&BSTR::from(rule_def.display_name))
                .map_err(|e| e.to_string())?;
            rule.SetDirection(NET_FW_RULE_DIR_IN)
                .map_err(|e| e.to_string())?;
            rule.SetProtocol(rule_def.protocol)
                .map_err(|e| e.to_string())?;
            rule.SetLocalPorts(&BSTR::from(rule_def.port))
                .map_err(|e| e.to_string())?;
            rule.SetApplicationName(&BSTR::from(rule_def.program.to_string_lossy().as_ref()))
                .map_err(|e| e.to_string())?;
            rule.SetAction(NET_FW_ACTION_ALLOW)
                .map_err(|e| e.to_string())?;
            rule.SetEnabled(VARIANT_TRUE)
                .map_err(|e| e.to_string())?;
            rule.SetProfiles(NET_FW_PROFILE2_ALL.0)
                .map_err(|e| e.to_string())?;

            rules.Add(&rule).map_err(|e| e.to_string())
        }
    }

    pub fn create_firewall_rules_elevated(install_dir: &Path) {
        if !SecUtils::is_run_as_admin() {
            Logger::error("Elevated permissions required to create firewall rules.");
            return;
        }

        let _com = unsafe { ComGuard::init() };
        let rules = match Self::open_firewall_rules() {
            Ok(r) => r,
            Err(err) => {
                Logger::error(&err);
                return;
            }
        };

        for rule in &Self::firewall_rules(install_dir) {
            if !rule.program.is_file() {
                continue;
            }

            match Self::rule_exists_in(&rules, rule.display_name, &rule.program) {
                Ok(true) => {
                    Logger::log(&format!(
                        "Firewall rule already exists: {}",
                        rule.display_name
                    ));
                    continue;
                }
                Ok(false) => {}
                Err(err) => {
                    Logger::error(&err);
                    continue;
                }
            }

            Logger::log(&format!(
                "Creating firewall rule: {} Inbound {} {} {}",
                rule.display_name,
                rule.protocol_name,
                rule.port,
                rule.program.display()
            ));

            if let Err(err) = Self::add_firewall_rule(&rules, rule) {
                Logger::error(&format!(
                    "Failed to create firewall rule '{}': {err}",
                    rule.display_name
                ));
            }
        }
    }

    pub fn remove_firewall_rules_elevated(install_dir: &Path) {
        use windows::core::BSTR;

        if !SecUtils::is_run_as_admin() {
            Logger::error("Elevated permissions required to remove firewall rules.");
            return;
        }

        let _com = unsafe { ComGuard::init() };
        let rules = match Self::open_firewall_rules() {
            Ok(r) => r,
            Err(err) => {
                Logger::error(&err);
                return;
            }
        };

        for rule in &Self::firewall_rules(install_dir) {
            if !rule.program.is_file() {
                continue;
            }

            match Self::rule_exists_in(&rules, rule.display_name, &rule.program) {
                Ok(true) => {}
                Ok(false) => continue,
                Err(err) => {
                    Logger::error(&err);
                    continue;
                }
            }

            Logger::log(&format!(
                "Removing firewall rule: {} Inbound {} {} {}",
                rule.display_name,
                rule.protocol_name,
                rule.port,
                rule.program.display()
            ));

            let remove_res = unsafe { rules.Remove(&BSTR::from(rule.display_name)) };
            if let Err(err) = remove_res {
                Logger::error(&format!(
                    "Failed to remove firewall rule '{}': {err}",
                    rule.display_name
                ));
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
