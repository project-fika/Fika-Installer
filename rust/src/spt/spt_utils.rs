use std::path::{Path, PathBuf};

use crate::globals::SptConstants;

pub struct SptUtils;

impl SptUtils {
    /// Resolves the SPT runtime directory within `path`.
    /// Prefers `SPT_Runtime`, falling back on Linux to `SPT` or `path` itself when a native
    /// `SPT.Server.Linux` binary is located there.
    pub fn resolve_spt_runtime_dir(path: &Path) -> PathBuf {
        let spt_runtime = path.join("SPT_Runtime");
        if spt_runtime.is_dir() {
            return spt_runtime;
        }

        #[cfg(not(windows))]
        {
            let spt_sub = path.join("SPT");
            if spt_sub.is_dir() && Self::find_existing_server_binary(&spt_sub).is_some() {
                return spt_sub;
            }
            if Self::find_existing_server_binary(path).is_some() {
                return path.to_path_buf();
            }
        }

        spt_runtime
    }

    pub fn find_existing_server_binary(spt_dir: &Path) -> Option<PathBuf> {
        #[cfg(not(windows))]
        {
            for name in [
                SptConstants::LINUX_SERVER_EXE_NAME,
                SptConstants::LINUX_SERVER_ALT_NAME,
                SptConstants::SERVER_EXE_NAME,
            ] {
                let candidate = spt_dir.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
            None
        }

        #[cfg(windows)]
        {
            let candidate = spt_dir.join(SptConstants::SERVER_EXE_NAME);
            if candidate.is_file() {
                Some(candidate)
            } else {
                None
            }
        }
    }

    pub fn resolve_server_exe(spt_dir: &Path) -> PathBuf {
        if let Some(existing) = Self::find_existing_server_binary(spt_dir) {
            return existing;
        }

        #[cfg(not(windows))]
        {
            // Keep constants referenced cleanly on all targets
            let _ = (
                SptConstants::LAUNCHER_EXE_NAME,
                SptConstants::LINUX_LAUNCHER_EXE_NAME,
                SptConstants::LINUX_LAUNCHER_ALT_NAME,
            );
            spt_dir.join(SptConstants::LINUX_SERVER_EXE_NAME)
        }

        #[cfg(windows)]
        {
            let _ = (
                SptConstants::LINUX_SERVER_EXE_NAME,
                SptConstants::LINUX_SERVER_ALT_NAME,
                SptConstants::LINUX_LAUNCHER_EXE_NAME,
                SptConstants::LINUX_LAUNCHER_ALT_NAME,
            );
            spt_dir.join(SptConstants::SERVER_EXE_NAME)
        }
    }

    pub fn is_spt_installed(path: &Path) -> bool {
        #[cfg(windows)]
        {
            let spt_path = path.join("SPT_Runtime");
            let spt_server_path = spt_path.join(SptConstants::SERVER_EXE_NAME);
            let spt_launcher_path = spt_path.join(SptConstants::LAUNCHER_EXE_NAME);
            spt_server_path.is_file() && spt_launcher_path.is_file()
        }

        #[cfg(not(windows))]
        {
            let spt_path = Self::resolve_spt_runtime_dir(path);

            // Native Linux server installations (`SPT.Server.Linux` / `SPT.Server`) often use
            // external launchers (Lutris, Heroic, Steam, umu-launcher) without SPT.Launcher.exe.
            if spt_path
                .join(SptConstants::LINUX_SERVER_EXE_NAME)
                .is_file()
                || spt_path
                    .join(SptConstants::LINUX_SERVER_ALT_NAME)
                    .is_file()
            {
                return true;
            }

            let win_server = spt_path.join(SptConstants::SERVER_EXE_NAME).is_file();
            let any_launcher = [
                SptConstants::LINUX_LAUNCHER_EXE_NAME,
                SptConstants::LINUX_LAUNCHER_ALT_NAME,
                SptConstants::LAUNCHER_EXE_NAME,
            ]
            .iter()
            .any(|name| spt_path.join(name).is_file());

            win_server && any_launcher
        }
    }

    pub fn is_spt_folder_detected(path: &Path) -> bool {
        if path.join("SPT_Runtime").is_dir() {
            return true;
        }

        #[cfg(not(windows))]
        {
            let spt_dir = Self::resolve_spt_runtime_dir(path);
            if Self::find_existing_server_binary(&spt_dir).is_some() {
                return true;
            }
        }

        false
    }
}
