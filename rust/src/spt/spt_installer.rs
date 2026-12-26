use std::fs;
use std::path::{Path, PathBuf};

use hdiffpatch_rs::patchers::HDiff;
use walkdir::WalkDir;

use crate::logger::Logger;
use crate::models::enums::install_method::InstallMethod;
use crate::utils::file_utils::FileUtils;

pub struct SptInstaller {
    spt_dir: PathBuf,
}

impl SptInstaller {
    pub fn new(spt_dir: &Path) -> Self {
        Self {
            spt_dir: spt_dir.to_path_buf(),
        }
    }

    pub fn install_spt(
        &self,
        install_dir: &Path,
        install_type: InstallMethod,
        headless: bool,
    ) -> bool {
        let mut exclude_files: Vec<&str> = vec![
            "FikaInstallerTemp",
            "Fika-Installer.exe",
            "Fika-Installer",
            "fika-installer.log",
            "SPTInstaller.exe",
            "Logs",
        ];

        if headless {
            exclude_files.extend(["SPT", "SPT.Launcher.lnk", "SPT.Server.lnk"]);
        }

        if install_type == InstallMethod::Symlink {
            let eft_data_folder_name = "EscapeFromTarkov_Data";
            exclude_files.push(eft_data_folder_name);

            let escape_from_tarkov_data_path = self.spt_dir.join(eft_data_folder_name);
            let escape_from_tarkov_data_fika_path = install_dir.join(eft_data_folder_name);

            Logger::log("Creating symlinks for EscapeFromTarkov_Data...");

            // Symlink contents of EscapeFromTarkov_Data except Managed/, which is hard-copied
            // to avoid issues with headless-on-same-PC setups (SPT 4.1 and earlier).
            if !FileUtils::symlink_children_except(
                &escape_from_tarkov_data_path,
                &escape_from_tarkov_data_fika_path,
                &["Managed"],
            ) {
                Logger::error_confirm("An error occurred when creating symlinks.", true);
                return false;
            }

            let managed_src = escape_from_tarkov_data_path.join("Managed");
            if managed_src.is_dir() {
                let managed_dst = escape_from_tarkov_data_fika_path.join("Managed");
                Logger::log("Copying EscapeFromTarkov_Data/Managed...");
                if !FileUtils::copy_folder(
                    &managed_src,
                    &managed_dst,
                    &[],
                    Logger::is_interactive(),
                ) {
                    Logger::error_confirm(
                        "An error occurred when copying EscapeFromTarkov_Data/Managed.",
                        true,
                    );
                    return false;
                }
            }
        }

        Logger::log("Copying client folder...");

        if !FileUtils::copy_folder(
            &self.spt_dir,
            install_dir,
            &exclude_files,
            Logger::is_interactive(),
        ) {
            Logger::error_confirm("An error occurred when copying the client files.", true);
            return false;
        }

        if headless {
            let spt_patches_dir = self
                .spt_dir
                .join("SPT_Runtime")
                .join("SPT_Data")
                .join("Launcher")
                .join("Patches");
            let spt_patches_dir_dest = install_dir
                .join("SPT_Runtime")
                .join("SPT_Data")
                .join("Launcher")
                .join("Patches");

            if !FileUtils::copy_folder(
                &spt_patches_dir,
                &spt_patches_dir_dest,
                &[],
                Logger::is_interactive(),
            ) {
                return false;
            }
        }

        true
    }

    pub fn install_spt_requirements(&self, install_dir: &Path) -> bool {
        Logger::log("Applying SPT patches...");

        if !self.apply_patches(install_dir) {
            Logger::error_confirm(
                "An error occurred when applying SPT patches. Please verify your SPT installation.",
                true,
            );
            return false;
        }

        #[cfg(windows)]
        {
            Logger::log("Generating SPT shortcuts...");

            if !self.generate_spt_shortcuts(install_dir) {
                Logger::error_confirm("An error occurred when creating SPT shortcuts.", true);
                return false;
            }
        }

        Logger::log("Cleaning up files...");

        if !self.cleanup_eft_files(install_dir) {
            Logger::error_confirm("An error occurred when cleaning up files.", true);
            return false;
        }

        true
    }

    /* License: NCSA Open Source License
     *
     * Copyright: SPT
     * AUTHORS:
     * waffle.lord
     */
    pub fn apply_patches(&self, install_dir: &Path) -> bool {
        let spt_patches_dir = install_dir
            .join("SPT_Runtime")
            .join("SPT_Data")
            .join("Launcher")
            .join("Patches");

        let entries = match fs::read_dir(&spt_patches_dir) {
            Ok(entries) => entries,
            Err(err) => {
                Logger::error(&err.to_string());
                return false;
            }
        };

        for entry_res in entries {
            let patch_entry = match entry_res {
                Ok(e) => e,
                Err(err) => {
                    Logger::error(&err.to_string());
                    return false;
                }
            };

            let patch_path = patch_entry.path();
            if !patch_path.is_dir() {
                continue;
            }

            for walk_res in WalkDir::new(&patch_path) {
                let walk_entry = match walk_res {
                    Ok(w) => w,
                    Err(err) => {
                        Logger::error(&err.to_string());
                        return false;
                    }
                };

                if !walk_entry.file_type().is_file() {
                    continue;
                }

                let file_path = walk_entry.path();
                let is_delta = file_path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext == "delta");
                if !is_delta {
                    continue;
                }

                let Ok(relative_file) = file_path.strip_prefix(&patch_path) else {
                    continue;
                };

                // Strip trailing ".delta" from the relative path
                let rel_lossy = relative_file.to_string_lossy();
                let target_rel_str = rel_lossy
                    .strip_suffix(".delta")
                    .unwrap_or(&rel_lossy);
                let target = install_dir.join(target_rel_str);

                if !target.is_file() {
                    let target_name = target
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    Logger::warning(&format!(
                        "Patch failed because target file does not exist: {target_name}."
                    ));
                    continue;
                }

                if !self.apply_patch(&target, file_path) {
                    return false;
                }
            }
        }

        true
    }

    /* License: NCSA Open Source License
     *
     * Copyright: SPT
     * AUTHORS:
     * waffle.lord
     */
    pub fn apply_patch(&self, target_file: &Path, patch_file: &Path) -> bool {
        let mut backup_os = target_file.as_os_str().to_os_string();
        backup_os.push(".spt-bak");
        let backup_file = PathBuf::from(backup_os);

        if !backup_file.is_file()
            && let Err(err) = fs::copy(target_file, &backup_file)
        {
            Logger::error(&err.to_string());
            return false;
        }

        let backup_str = backup_file.to_string_lossy().into_owned();
        let patch_str = patch_file.to_string_lossy().into_owned();
        let target_str = target_file.to_string_lossy().into_owned();

        let applied = std::panic::catch_unwind(|| {
            let mut patcher = HDiff::new(backup_str, patch_str, target_str);
            patcher.apply()
        })
        .unwrap_or(false);

        if !applied {
            Logger::error(&format!("Failed to patch: {}!", target_file.display()));
            return false;
        }

        true
    }

    #[cfg(windows)]
    pub fn generate_spt_shortcuts(&self, install_dir: &Path) -> bool {
        let spt_folder = install_dir.join("SPT");

        let spt_launcher_path = spt_folder.join("SPT.Launcher.exe");
        if spt_launcher_path.is_file() {
            let spt_launcher_shortcut_path = install_dir.join("SPT.Launcher.lnk");
            if spt_launcher_shortcut_path.is_file()
                && let Err(err) = fs::remove_file(&spt_launcher_shortcut_path)
            {
                Logger::error(&err.to_string());
                return false;
            }

            if let Err(err) = FileUtils::create_shortcut(
                &spt_launcher_shortcut_path,
                &spt_launcher_path,
                &spt_folder,
                &spt_launcher_path,
                "SPT Launcher",
            ) {
                Logger::error(&err);
                return false;
            }
        }

        let spt_server_path = spt_folder.join("SPT.Server.exe");
        if spt_server_path.is_file() {
            let spt_server_shortcut_path = install_dir.join("SPT.Server.lnk");
            if spt_server_shortcut_path.is_file()
                && let Err(err) = fs::remove_file(&spt_server_shortcut_path)
            {
                Logger::error(&err.to_string());
                return false;
            }

            if let Err(err) = FileUtils::create_shortcut(
                &spt_server_shortcut_path,
                &spt_server_path,
                &spt_folder,
                &spt_server_path,
                "SPT Server",
            ) {
                Logger::error(&err);
                return false;
            }
        }

        true
    }

    pub fn cleanup_eft_files(&self, install_dir: &Path) -> bool {
        const FILES_TO_CLEANUP: &[&str] = &[
            "BattlEye",
            "Logs",
            "ConsistencyInfo",
            "EscapeFromTarkov_BE.exe",
            "Uninstall.exe",
            "UnityCrashHandler64.exe",
            "WinPixEventRuntime.dll",
        ];

        for item in FILES_TO_CLEANUP {
            let file_path = install_dir.join(item);

            if file_path.is_dir()
                && let Err(err) = fs::remove_dir_all(&file_path)
            {
                Logger::error(&err.to_string());
                return false;
            }

            if file_path.is_file()
                && let Err(err) = fs::remove_file(&file_path)
            {
                Logger::error(&err.to_string());
                return false;
            }
        }

        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_up_eft_files_and_applies_hdiff13_patch() {
        let temp = std::env::temp_dir().join(format!("fika_test_patch_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp);
        fs::create_dir_all(temp.join("BattlEye")).unwrap();
        fs::write(temp.join("BattlEye").join("BEClient_x64.dll"), b"be").unwrap();
        fs::write(temp.join("EscapeFromTarkov_BE.exe"), b"be_exe").unwrap();
        fs::write(temp.join("EscapeFromTarkov.exe"), b"keep_me").unwrap();

        let installer = SptInstaller::new(&temp);
        assert!(installer.cleanup_eft_files(&temp));
        assert!(!temp.join("BattlEye").exists());
        assert!(!temp.join("EscapeFromTarkov_BE.exe").exists());
        assert!(temp.join("EscapeFromTarkov.exe").is_file());

        // Minimal valid uncompressed HDIFF13 patch turning "ABCD" into "ABXY"
        let mut hdiff13: Vec<u8> = Vec::new();
        hdiff13.extend_from_slice(b"HDIFF13&\0");
        hdiff13.extend_from_slice(&[
            4, 4, 1, // newDataSize=4, oldDataSize=4, coverCount=1
            3, 0, // cover_buf_size=3, compress=0
            1, 0, // rle_ctrlBuf_size=1, compress=0
            0, 0, // rle_codeBuf_size=0, compress=0
            2, 0, // newDataDiff_size=2, compress=0
            0x00, 0x00, 0x02, // cover: oldPos=0, inc_newPos=0, length=2
            0x03, // rle0 length = 3 + 1 = 4 bytes (full newDataSize)
            b'X', b'Y', // trailing newDataDiff after cover
        ]);

        let patch_dir = temp
            .join("SPT_Runtime")
            .join("SPT_Data")
            .join("Launcher")
            .join("Patches")
            .join("core");
        fs::create_dir_all(&patch_dir).unwrap();
        let target_dll = temp.join("test.dll");
        fs::write(&target_dll, b"ABCD").unwrap();
        fs::write(patch_dir.join("test.dll.delta"), &hdiff13).unwrap();

        assert!(installer.apply_patches(&temp));
        assert_eq!(fs::read(&target_dll).unwrap(), b"ABXY");
        assert_eq!(fs::read(temp.join("test.dll.spt-bak")).unwrap(), b"ABCD");

        let _ = fs::remove_dir_all(&temp);
    }
}
