use std::path::Path;

use crate::logger::Logger;

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessWindowStyle {
    Hidden,
    Minimized,
}

pub struct ProcUtils;

impl ProcUtils {
    #[cfg(windows)]
    pub fn execute(
        path: &Path,
        args: &str,
        window_style: ProcessWindowStyle,
        elevated: bool,
    ) -> Option<i32> {
        use std::os::windows::ffi::OsStrExt;
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};
        use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
        use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWMINIMIZED};
        use windows::core::PCWSTR;

        fn to_wide(s: &std::ffi::OsStr) -> Vec<u16> {
            s.encode_wide().chain(std::iter::once(0)).collect()
        }

        let verb_w = to_wide(std::ffi::OsStr::new(if elevated { "runas" } else { "open" }));
        let file_w = to_wide(path.as_os_str());
        let params_w = to_wide(std::ffi::OsStr::new(args));
        let dir_w = path.parent().map(|p| to_wide(p.as_os_str()));

        let show_cmd = match window_style {
            ProcessWindowStyle::Hidden => SW_HIDE.0 as i32,
            ProcessWindowStyle::Minimized => SW_SHOWMINIMIZED.0 as i32,
        };

        let mut sei = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS,
            lpVerb: PCWSTR(verb_w.as_ptr()),
            lpFile: PCWSTR(file_w.as_ptr()),
            lpParameters: PCWSTR(params_w.as_ptr()),
            lpDirectory: dir_w
                .as_ref()
                .map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr())),
            nShow: show_cmd,
            ..Default::default()
        };

        unsafe {
            if let Err(err) = ShellExecuteExW(&mut sei) {
                Logger::error(&err.to_string());
                return None;
            }

            if sei.hProcess.is_invalid() {
                return Some(0);
            }

            let _ = WaitForSingleObject(sei.hProcess, INFINITE);
            let mut exit_code: u32 = 0;
            let ok = GetExitCodeProcess(sei.hProcess, &mut exit_code).is_ok();
            let _ = CloseHandle(sei.hProcess);

            if ok {
                Some(exit_code as i32)
            } else {
                None
            }
        }
    }

    #[cfg(not(windows))]
    #[allow(dead_code)]
    pub fn execute(
        path: &Path,
        args: &[&str],
        _window_style: ProcessWindowStyle,
        elevated: bool,
    ) -> Option<i32> {
        use std::process::{Command, Stdio};

        let mut cmd = if elevated && !crate::utils::sec_utils::SecUtils::is_run_as_admin() {
            let mut sudo_cmd = Command::new("sudo");
            sudo_cmd.arg(path);
            sudo_cmd
        } else {
            Command::new(path)
        };

        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            cmd.current_dir(parent);
        }

        cmd.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        match cmd.status() {
            Ok(status) => Some(status.code().unwrap_or(1)),
            Err(err) => {
                Logger::error(&err.to_string());
                None
            }
        }
    }

    #[cfg(windows)]
    pub fn is_process_running(process_name: &str) -> bool {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        };

        let target_base = process_name
            .strip_suffix(".exe")
            .unwrap_or(process_name)
            .to_ascii_lowercase();
        let target_exe = format!("{target_base}.exe");

        unsafe {
            let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
                return false;
            };

            let mut entry = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };

            let mut found = false;
            if Process32FirstW(snapshot, &mut entry).is_ok() {
                loop {
                    let end = entry
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(entry.szExeFile.len());
                    let exe_name = String::from_utf16_lossy(&entry.szExeFile[..end]).to_ascii_lowercase();
                    if exe_name == target_base || exe_name == target_exe {
                        found = true;
                        break;
                    }
                    if Process32NextW(snapshot, &mut entry).is_err() {
                        break;
                    }
                }
            }

            let _ = CloseHandle(snapshot);
            found
        }
    }

    #[cfg(not(windows))]
    pub fn is_process_running(process_name: &str) -> bool {
        let target_base = process_name
            .strip_suffix(".exe")
            .unwrap_or(process_name)
            .to_ascii_lowercase();
        let target_exe = format!("{target_base}.exe");

        let Ok(entries) = std::fs::read_dir("/proc") else {
            return false;
        };

        for entry in entries.flatten() {
            let file_name = entry.file_name();
            let Some(pid_str) = file_name.to_str() else {
                continue;
            };
            if !pid_str.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }

            let proc_path = entry.path();
            if let Ok(comm) = std::fs::read_to_string(proc_path.join("comm")) {
                let comm_lower = comm.trim().to_ascii_lowercase();
                if comm_lower == target_base || comm_lower == target_exe {
                    return true;
                }
            }

            if let Ok(cmdline) = std::fs::read(proc_path.join("cmdline")) {
                for arg in cmdline.split(|&b| b == 0) {
                    if arg.is_empty() {
                        continue;
                    }
                    let arg_str = String::from_utf8_lossy(arg);
                    // Handle both forward and backslash paths (e.g. Wine command lines)
                    let base = arg_str
                        .rsplit(['/', '\\'])
                        .next()
                        .unwrap_or(&arg_str)
                        .to_ascii_lowercase();
                    if base == target_base || base == target_exe {
                        return true;
                    }
                }
            }
        }

        false
    }
}
