use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use flate2::read::GzDecoder;
use tar::Archive;
use walkdir::WalkDir;
use zip::ZipArchive;

use crate::logger::Logger;
use crate::ui::progress_bar::ProgressBar;
use crate::utils::http_utils;

pub struct FileUtils;

impl FileUtils {
    pub fn has_gui_folder_picker() -> bool {
        #[cfg(windows)]
        {
            true
        }

        #[cfg(not(windows))]
        {
            let has_display = std::env::var_os("DISPLAY").is_some()
                || std::env::var_os("WAYLAND_DISPLAY").is_some();
            if !has_display {
                return false;
            }
            Self::command_exists("zenity") || Self::command_exists("kdialog")
        }
    }

    #[cfg(not(windows))]
    fn command_exists(program: &str) -> bool {
        use std::process::{Command, Stdio};

        Command::new("which")
            .arg(program)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    pub fn browse_folder(description: &str) -> PathBuf {
        #[cfg(windows)]
        {
            if let Some(selected) = Self::browse_folder_windows(description) {
                return selected;
            }
            return PathBuf::new();
        }

        #[cfg(not(windows))]
        {
            if let Some(selected) = Self::browse_folder_linux_gui(description) {
                return selected;
            }
            Self::prompt_folder_terminal(description)
        }
    }

    #[cfg(windows)]
    fn browse_folder_windows(description: &str) -> Option<PathBuf> {
        use std::os::windows::ffi::OsStrExt;
        use windows::Win32::System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoTaskMemFree, CoUninitialize,
        };
        use windows::Win32::UI::Shell::{
            FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH,
        };
        use windows::core::PCWSTR;

        unsafe {
            let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let should_uninit = hr.is_ok();

            let result = (|| -> Option<PathBuf> {
                let dialog: IFileOpenDialog =
                    CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;

                let options = dialog.GetOptions().ok()?;
                dialog
                    .SetOptions(options | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)
                    .ok()?;

                let title_w: Vec<u16> = std::ffi::OsStr::new(description)
                    .encode_wide()
                    .chain(std::iter::once(0))
                    .collect();
                let _ = dialog.SetTitle(PCWSTR(title_w.as_ptr()));

                if dialog.Show(None).is_err() {
                    return None;
                }

                let item = dialog.GetResult().ok()?;
                let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
                let path_str = pwstr.to_string().ok();
                CoTaskMemFree(Some(pwstr.0.cast()));

                let path_str = path_str?;
                let trimmed = path_str.trim();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(PathBuf::from(trimmed))
                }
            })();

            if should_uninit {
                CoUninitialize();
            }

            result
        }
    }

    #[cfg(not(windows))]
    fn browse_folder_linux_gui(description: &str) -> Option<PathBuf> {
        use std::process::Command;

        let has_display = std::env::var_os("DISPLAY").is_some()
            || std::env::var_os("WAYLAND_DISPLAY").is_some();
        if !has_display {
            return None;
        }

        if let Ok(output) = Command::new("zenity")
            .args([
                "--file-selection",
                "--directory",
                &format!("--title={description}"),
            ])
            .output()
        {
            if output.status.success() {
                let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
                return Some(PathBuf::from(path));
            }
            // User cancelled dialog
            return Some(PathBuf::new());
        }

        if let Ok(output) = Command::new("kdialog")
            .args(["--getexistingdirectory", ".", "--title", description])
            .output()
        {
            if output.status.success() {
                let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
                return Some(PathBuf::from(path));
            }
            return Some(PathBuf::new());
        }

        None
    }

    #[cfg(not(windows))]
    fn prompt_folder_terminal(description: &str) -> PathBuf {
        use crate::utils::con_utils::ConUtils;

        println!("{description}");
        print!("Folder path (leave empty to cancel): ");
        let _ = io::stdout().flush();

        ConUtils::set_cursor_visible(true);
        let mut input = String::new();
        let read_ok = io::stdin().read_line(&mut input).is_ok();
        if Logger::is_interactive() {
            ConUtils::set_cursor_visible(false);
        }

        if !read_ok {
            return PathBuf::new();
        }

        let trimmed = input.trim().trim_matches('"').trim_matches('\'');
        if trimmed.is_empty() {
            PathBuf::new()
        } else {
            Self::expand_tilde(trimmed)
        }
    }

    #[cfg(not(windows))]
    fn expand_tilde(path_str: &str) -> PathBuf {
        if path_str == "~"
            && let Some(home) = std::env::var_os("HOME")
        {
            return PathBuf::from(home);
        }
        if let Some(rest) = path_str.strip_prefix("~/")
            && let Some(home) = std::env::var_os("HOME")
        {
            return PathBuf::from(home).join(rest);
        }
        PathBuf::from(path_str)
    }

    pub fn copy_folder(
        source_path: &Path,
        destination_path: &Path,
        exclusions: &[&str],
        show_progress: bool,
    ) -> bool {
        let mut all_files: Vec<PathBuf> = Vec::new();

        for entry in WalkDir::new(source_path).into_iter().filter_map(Result::ok) {
            if !entry.file_type().is_file() {
                continue;
            }
            let file_path = entry.path();
            let Ok(relative_path) = file_path.strip_prefix(source_path) else {
                continue;
            };

            let is_excluded = exclusions
                .iter()
                .any(|ex| relative_path == Path::new(ex) || relative_path.starts_with(ex));

            if !is_excluded {
                all_files.push(file_path.to_path_buf());
            }
        }

        let total_files = all_files.len();
        let mut files_copied = 0usize;

        let mut progress_bar = if show_progress {
            Some(ProgressBar::new("", 50))
        } else {
            None
        };

        let copy_result: Result<(), String> = (|| {
            for file_path in &all_files {
                let relative_path = file_path
                    .strip_prefix(source_path)
                    .map_err(|e| e.to_string())?;
                let file_name = file_path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let dest_file = destination_path.join(relative_path);
                let Some(dest_dir) = dest_file.parent() else {
                    continue;
                };
                if dest_dir.as_os_str().is_empty() {
                    continue;
                }

                if let Some(pb) = progress_bar.as_mut() {
                    let message = format!("Copying: {file_name}");
                    let progress = if total_files > 0 {
                        files_copied as f64 / total_files as f64
                    } else {
                        1.0
                    };
                    pb.draw_with_message(&message, progress);
                }

                if !dest_dir.is_dir() {
                    fs::create_dir_all(dest_dir).map_err(|e| e.to_string())?;
                }

                fs::copy(file_path, &dest_file).map_err(|e| e.to_string())?;
                files_copied += 1;
            }
            Ok(())
        })();

        if let Some(mut pb) = progress_bar {
            pb.dispose();
        }

        match copy_result {
            Ok(()) => true,
            Err(err) => {
                Logger::error(&err);
                false
            }
        }
    }

    pub fn download_file(download_url: &str, output_path: &Path, show_progress: bool) -> bool {
        let mut progress_bar = if show_progress {
            Some(ProgressBar::new("", 50))
        } else {
            None
        };

        let download_result: Result<(), String> = (|| {
            let Some(directory_path) = output_path.parent() else {
                return Err("Invalid output directory path.".to_string());
            };

            if !directory_path.as_os_str().is_empty() && !directory_path.is_dir() {
                fs::create_dir_all(directory_path).map_err(|e| e.to_string())?;
            }

            let file_name = output_path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();

            let agent = http_utils::build_standard_agent(Some(Duration::from_secs(30 * 60)));
            let mut response = agent
                .get(download_url)
                .header("User-Agent", "FikaInstaller")
                .call()
                .map_err(|e| e.to_string())?;

            let total_bytes: Option<u64> = response
                .headers()
                .get("content-length")
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.parse::<u64>().ok())
                .filter(|&len| len > 0);

            let mut reader = response.body_mut().as_reader();
            let mut file_stream = File::create(output_path).map_err(|e| e.to_string())?;

            let mut buffer = [0u8; 8192];
            let mut total_read: u64 = 0;

            loop {
                let read = reader.read(&mut buffer).map_err(|e| e.to_string())?;
                if read == 0 {
                    break;
                }
                file_stream
                    .write_all(&buffer[..read])
                    .map_err(|e| e.to_string())?;
                total_read += read as u64;

                if let (Some(total), Some(pb)) = (total_bytes, progress_bar.as_mut()) {
                    let progress = (total_read as f64 / total as f64).clamp(0.0, 1.0);
                    pb.draw_with_message(&format!("Downloading: {file_name}"), progress);
                }
            }

            file_stream.flush().map_err(|e| e.to_string())?;
            Ok(())
        })();

        if let Some(mut pb) = progress_bar {
            pb.dispose();
        }

        match download_result {
            Ok(()) => true,
            Err(err) => {
                Logger::error(&err);
                false
            }
        }
    }

    pub fn extract_archive(archive_path: &Path, output_directory: &Path) -> bool {
        let name_lower = archive_path
            .file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();

        if name_lower.ends_with(".tar.gz") || name_lower.ends_with(".tgz") {
            Self::extract_tar_gz(archive_path, output_directory)
        } else {
            Self::extract_zip(archive_path, output_directory)
        }
    }

    pub fn extract_tar_gz(tar_gz_path: &Path, output_directory: &Path) -> bool {
        let extract_result: Result<(), String> = (|| {
            fs::create_dir_all(output_directory).map_err(|e| e.to_string())?;
            let file = File::open(tar_gz_path).map_err(|e| e.to_string())?;
            let gz = GzDecoder::new(file);
            let mut archive = Archive::new(gz);
            archive.set_preserve_permissions(true);

            let entries = archive.entries().map_err(|e| e.to_string())?;
            for entry_res in entries {
                let mut entry = entry_res.map_err(|e| e.to_string())?;
                entry
                    .unpack_in(output_directory)
                    .map_err(|e| e.to_string())?;
            }

            Ok(())
        })();

        match extract_result {
            Ok(()) => true,
            Err(err) => {
                Logger::error(&err);
                false
            }
        }
    }

    pub fn extract_zip(zip_file_path: &Path, output_directory: &Path) -> bool {
        let extract_result: Result<(), String> = (|| {
            fs::create_dir_all(output_directory).map_err(|e| e.to_string())?;
            let file = File::open(zip_file_path).map_err(|e| e.to_string())?;
            let mut archive = ZipArchive::new(file).map_err(|e| e.to_string())?;

            for i in 0..archive.len() {
                let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
                let Some(enclosed_path) = entry.enclosed_name() else {
                    continue;
                };
                let out_path = output_directory.join(enclosed_path);

                if entry.is_dir() {
                    fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
                } else {
                    if let Some(parent) = out_path.parent() {
                        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                    }
                    let mut outfile = File::create(&out_path).map_err(|e| e.to_string())?;
                    io::copy(&mut entry, &mut outfile).map_err(|e| e.to_string())?;
                }

                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    if let Some(mode) = entry.unix_mode() {
                        let _ = fs::set_permissions(&out_path, fs::Permissions::from_mode(mode));
                    }
                }
            }

            Ok(())
        })();

        match extract_result {
            Ok(()) => true,
            Err(err) => {
                Logger::error(&err);
                false
            }
        }
    }

    /// Creates a real directory at `to_dir` and symlinks every immediate child of `from_dir`
    /// into it, except entries whose names match `excluded_names` (case-insensitive).
    /// On Windows without admin/Developer Mode, batches all symlinks into a single UAC prompt.
    pub fn symlink_children_except(
        from_dir: &Path,
        to_dir: &Path,
        excluded_names: &[&str],
    ) -> bool {
        if let Err(err) = fs::create_dir_all(to_dir) {
            Logger::error(&err.to_string());
            return false;
        }

        #[cfg(unix)]
        {
            return Self::symlink_children_except_elevated(from_dir, to_dir, excluded_names);
        }

        #[cfg(windows)]
        {
            use crate::utils::proc_utils::{ProcUtils, ProcessWindowStyle};
            use crate::utils::sec_utils::SecUtils;

            if SecUtils::is_run_as_admin() {
                return Self::symlink_children_except_elevated(from_dir, to_dir, excluded_names);
            }

            // Try directly first (works un-elevated when Developer Mode is enabled).
            let entries = match fs::read_dir(from_dir) {
                Ok(e) => e,
                Err(err) => {
                    Logger::error(&err.to_string());
                    return false;
                }
            };

            let mut needs_elevation = false;
            for entry_res in entries {
                let entry = match entry_res {
                    Ok(e) => e,
                    Err(err) => {
                        Logger::error(&err.to_string());
                        return false;
                    }
                };
                let name = entry.file_name();
                let name_str = name.to_string_lossy();
                if excluded_names
                    .iter()
                    .any(|ex| name_str.eq_ignore_ascii_case(ex))
                {
                    continue;
                }
                let src = entry.path();
                let dst = to_dir.join(&name);
                if fs::symlink_metadata(&dst).is_ok() {
                    continue;
                }

                let res = if src.is_dir() {
                    std::os::windows::fs::symlink_dir(&src, &dst)
                } else {
                    std::os::windows::fs::symlink_file(&src, &dst)
                };
                if res.is_err() {
                    needs_elevation = true;
                    break;
                }
            }

            if !needs_elevation {
                return true;
            }

            let Ok(exe_path) = std::env::current_exe() else {
                Logger::error("Failed to run elevated process.");
                return false;
            };

            let mut args = format!(
                "create-symlink-dir-contents \"{}\" \"{}\"",
                from_dir.display(),
                to_dir.display()
            );
            for ex in excluded_names {
                args.push(' ');
                args.push('"');
                args.push_str(ex);
                args.push('"');
            }

            let Some(exit_code) =
                ProcUtils::execute(&exe_path, &args, ProcessWindowStyle::Minimized, true)
            else {
                Logger::error("Failed to run elevated process.");
                return false;
            };

            exit_code == 0
        }
    }

    pub fn symlink_children_except_elevated(
        from_dir: &Path,
        to_dir: &Path,
        excluded_names: &[&str],
    ) -> bool {
        if let Err(err) = fs::create_dir_all(to_dir) {
            Logger::error(&err.to_string());
            return false;
        }

        let entries = match fs::read_dir(from_dir) {
            Ok(e) => e,
            Err(err) => {
                Logger::error(&err.to_string());
                return false;
            }
        };

        for entry_res in entries {
            let entry = match entry_res {
                Ok(e) => e,
                Err(err) => {
                    Logger::error(&err.to_string());
                    return false;
                }
            };

            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if excluded_names
                .iter()
                .any(|ex| name_str.eq_ignore_ascii_case(ex))
            {
                continue;
            }

            let src = entry.path();
            let dst = to_dir.join(&name);
            if fs::symlink_metadata(&dst).is_ok() {
                continue;
            }

            if !Self::create_folder_symlink_elevated(&src, &dst) {
                return false;
            }
        }

        true
    }

    /// Creates a symbolic link at `to_path` pointing to `from_path` (auto-detecting directory vs file).
    pub fn create_folder_symlink_elevated(from_path: &Path, to_path: &Path) -> bool {
        if let Some(parent) = to_path.parent()
            && !parent.as_os_str().is_empty()
            && let Err(err) = fs::create_dir_all(parent)
        {
            Logger::error(&err.to_string());
            return false;
        }

        #[cfg(windows)]
        let res = if from_path.is_dir() {
            std::os::windows::fs::symlink_dir(from_path, to_path)
        } else {
            std::os::windows::fs::symlink_file(from_path, to_path)
        };

        #[cfg(unix)]
        let res = std::os::unix::fs::symlink(from_path, to_path);

        match res {
            Ok(()) => true,
            Err(err) => {
                Logger::error(&err.to_string());
                false
            }
        }
    }

    #[cfg(windows)]
    pub fn create_shortcut(
        shortcut_path: &Path,
        target_path: &Path,
        working_dir: &Path,
        icon_path: &Path,
        description: &str,
    ) -> Result<(), String> {
        use std::os::windows::ffi::OsStrExt;
        use windows::Win32::System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoUninitialize, IPersistFile,
        };
        use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
        use windows::core::{Interface, PCWSTR};

        fn to_wide(s: &std::ffi::OsStr) -> Vec<u16> {
            s.encode_wide().chain(std::iter::once(0)).collect()
        }

        unsafe {
            let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let should_uninit = hr.is_ok();

            let res = (|| -> Result<(), String> {
                let shell_link: IShellLinkW =
                    CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
                        .map_err(|e| e.to_string())?;

                let target_w = to_wide(target_path.as_os_str());
                let work_w = to_wide(working_dir.as_os_str());
                let icon_w = to_wide(icon_path.as_os_str());
                let desc_w = to_wide(std::ffi::OsStr::new(description));
                let shortcut_w = to_wide(shortcut_path.as_os_str());

                shell_link
                    .SetPath(PCWSTR(target_w.as_ptr()))
                    .map_err(|e| e.to_string())?;
                shell_link
                    .SetWorkingDirectory(PCWSTR(work_w.as_ptr()))
                    .map_err(|e| e.to_string())?;
                shell_link
                    .SetIconLocation(PCWSTR(icon_w.as_ptr()), 0)
                    .map_err(|e| e.to_string())?;
                shell_link
                    .SetDescription(PCWSTR(desc_w.as_ptr()))
                    .map_err(|e| e.to_string())?;

                let persist_file: IPersistFile =
                    shell_link.cast().map_err(|e| e.to_string())?;
                persist_file
                    .Save(PCWSTR(shortcut_w.as_ptr()), true)
                    .map_err(|e| e.to_string())?;

                Ok(())
            })();

            if should_uninit {
                CoUninitialize();
            }

            res
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_folder_with_exclusions_and_extracts_zip() {
        use zip::write::SimpleFileOptions;

        let base = std::env::temp_dir().join(format!("fika_test_files_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let src = base.join("src");
        let dst = base.join("dst");
        fs::create_dir_all(src.join("Logs")).unwrap();
        fs::create_dir_all(src.join("BepInEx")).unwrap();

        fs::write(src.join("Logs").join("skip.log"), b"skip").unwrap();
        fs::write(src.join("Fika-Installer.exe"), b"skip_exe").unwrap();
        fs::write(src.join("BepInEx").join("keep.dll"), b"keep").unwrap();

        assert!(FileUtils::copy_folder(
            &src,
            &dst,
            &["Logs", "Fika-Installer.exe"],
            false
        ));
        assert!(!dst.join("Logs").exists());
        assert!(!dst.join("Fika-Installer.exe").exists());
        assert_eq!(fs::read(dst.join("BepInEx").join("keep.dll")).unwrap(), b"keep");

        let zip_path = base.join("sample.zip");
        {
            let file = File::create(&zip_path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            zip.start_file("BepInEx/plugins/Fika/Fika.Core.dll", SimpleFileOptions::default())
                .unwrap();
            zip.write_all(b"fika_core_bytes").unwrap();
            zip.finish().unwrap();
        }

        let extract_dir = base.join("extracted");
        assert!(FileUtils::extract_zip(&zip_path, &extract_dir));
        assert_eq!(
            fs::read(
                extract_dir
                    .join("BepInEx")
                    .join("plugins")
                    .join("Fika")
                    .join("Fika.Core.dll")
            )
            .unwrap(),
            b"fika_core_bytes"
        );

        let tar_gz_path = base.join("manager-linux-x64.tar.gz");
        {
            let file = File::create(&tar_gz_path).unwrap();
            let enc = flate2::write::GzEncoder::new(file, flate2::Compression::default());
            let mut tar_builder = tar::Builder::new(enc);
            let payload = b"#!/bin/sh\necho headless\n";
            let mut header = tar::Header::new_gnu();
            header.set_size(payload.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            tar_builder
                .append_data(&mut header, "FikaHeadlessManager", &payload[..])
                .unwrap();
            let enc = tar_builder.into_inner().unwrap();
            enc.finish().unwrap();
        }

        let tar_extract_dir = base.join("tar_extracted");
        assert!(FileUtils::extract_archive(&tar_gz_path, &tar_extract_dir));
        assert!(tar_extract_dir.join("FikaHeadlessManager").is_file());

        let _ = fs::remove_dir_all(&base);
    }
}
