use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use regex::Regex;

use crate::github::GitHub;
use crate::globals::{EftConstants, Installer};
use crate::logger::Logger;
use crate::models::fika::fika_release::FikaRelease;
use crate::models::github::github_asset::GitHubAsset;
use crate::models::github::github_release::GitHubRelease;
use crate::utils::file_utils::FileUtils;
use crate::utils::pe_utils::PeUtils;

pub struct FikaInstaller {
    install_dir: PathBuf,
}

impl FikaInstaller {
    pub fn new(install_dir: &Path) -> Self {
        Self {
            install_dir: install_dir.to_path_buf(),
        }
    }

    pub fn install_release_list(&self, fika_release_list: &[FikaRelease]) -> bool {
        for release in fika_release_list {
            if !self.install_release(release) {
                return false;
            }
        }
        true
    }

    pub fn install_release(&self, fika_release: &FikaRelease) -> bool {
        let Some(github_releases) = GitHub::get_releases_from_url(fika_release.url) else {
            Logger::error_confirm("Failed to retrieve releases from Github.", true);
            return false;
        };

        let current_eft_version = self.get_eft_version();
        match current_eft_version.as_deref() {
            Some(ver) => Logger::log(&format!("Detected EFT version: {ver}")),
            None => Logger::warning(&format!(
                "Could not read EFT version from {}.",
                self.install_dir.join(EftConstants::GAME_EXE_NAME).display()
            )),
        }

        let github_release = match self
            .select_compatible_release(&github_releases, current_eft_version.as_deref())
        {
            Ok(release) => release,
            Err(err) => {
                Logger::error_confirm(&err, true);
                return false;
            }
        };

        Logger::log(&format!(
            "Selected {} release: {}",
            fika_release.name, github_release.name
        ));

        let Some(asset) = Self::select_release_asset(github_release, fika_release.name, cfg!(unix))
        else {
            Logger::error_confirm("Failed to retrieve asset from release.", true);
            return false;
        };

        let temp_dir = Installer::temp_dir();

        if !self.download_release(asset, &temp_dir) {
            Logger::error_confirm("Failed to download release.", true);
            return false;
        }

        let release_archive_path = temp_dir.join(&asset.name);

        if !self.extract_release(&release_archive_path, &self.install_dir) {
            Logger::error_confirm("Failed to extract release.", true);
            return false;
        }

        true
    }

    pub fn select_compatible_release<'a>(
        &self,
        releases: &'a [GitHubRelease],
        current_eft_version: Option<&str>,
    ) -> Result<&'a GitHubRelease, String> {
        let candidates: Vec<&GitHubRelease> = releases.iter().filter(|r| !r.draft).collect();
        if candidates.is_empty() {
            return Err("No releases found on GitHub.".to_string());
        }

        // Enforce EFT-version matching when the repo's newest non-draft release advertises
        // `Compatible with EFT <version>` (Fika-Plugin, Fika-Server-CSharp, Fika-Headless).
        // Companion tools without EFT version tags (e.g. Fika-Headless-Manager) fall through
        // to the newest non-draft release.
        let newest_has_eft_version =
            self.get_compatible_eft_version_from_release(candidates[0]).is_some();

        if newest_has_eft_version {
            let Some(current) = current_eft_version.filter(|v| !v.is_empty()) else {
                return Err(format!(
                    "Could not determine Escape From Tarkov version from {}. Refusing to install the latest release blindly.",
                    EftConstants::GAME_EXE_NAME
                ));
            };

            if let Some(stable_match) = candidates.iter().copied().find(|r| {
                !r.prerelease
                    && self
                        .get_compatible_eft_version_from_release(r)
                        .as_deref()
                        == Some(current)
            }) {
                return Ok(stable_match);
            }

            if let Some(any_match) = candidates.iter().copied().find(|r| {
                self.get_compatible_eft_version_from_release(r).as_deref() == Some(current)
            }) {
                return Ok(any_match);
            }

            return Err(format!(
                "No compatible release found in the latest {} releases for Escape From Tarkov version {current}.",
                releases.len()
            ));
        }

        if let Some(stable) = candidates.iter().copied().find(|r| !r.prerelease) {
            return Ok(stable);
        }

        Ok(candidates[0])
    }

    fn normalize_asset_tokens(name: &str) -> String {
        let mut out = String::with_capacity(name.len());
        let mut prev_space = true;
        for ch in name.chars() {
            if ch.is_ascii_alphanumeric() {
                out.push(ch.to_ascii_lowercase());
                prev_space = false;
            } else if !prev_space {
                out.push(' ');
                prev_space = true;
            }
        }
        out.trim().to_string()
    }

    fn matches_release_name(asset_name: &str, release_name: &str) -> bool {
        if asset_name.contains(release_name) {
            return true;
        }
        let norm_asset = Self::normalize_asset_tokens(asset_name);
        let norm_release = Self::normalize_asset_tokens(release_name);
        !norm_release.is_empty() && norm_asset.contains(&norm_release)
    }

    fn is_supported_archive(name_lower: &str) -> bool {
        name_lower.ends_with(".zip")
            || name_lower.ends_with(".tar.gz")
            || name_lower.ends_with(".tgz")
    }

    fn matches_current_linux_arch(name_lower: &str) -> bool {
        let mentions_arm = name_lower.contains("arm64") || name_lower.contains("aarch64");
        let mentions_x64 = name_lower.contains("x64")
            || name_lower.contains("x86_64")
            || name_lower.contains("amd64");

        if cfg!(target_arch = "aarch64") {
            mentions_arm || !mentions_x64
        } else {
            mentions_x64 || !mentions_arm
        }
    }

    pub fn select_release_asset<'a>(
        github_release: &'a GitHubRelease,
        release_name: &str,
        prefer_linux: bool,
    ) -> Option<&'a GitHubAsset> {
        if prefer_linux {
            // 1. Prefer a dedicated Linux archive (e.g. "Fika Headless Manager 1.5.1-linux-x64.tar.gz")
            if let Some(linux_asset) = github_release.assets.iter().find(|asset| {
                let lower = asset.name.to_ascii_lowercase();
                Self::matches_release_name(&asset.name, release_name)
                    && Self::is_supported_archive(&lower)
                    && lower.contains("linux")
                    && Self::matches_current_linux_arch(&lower)
            }) {
                return Some(linux_asset);
            }

            // 2. Fall back to platform-agnostic archive (e.g. Fika.Release.*.zip, Fika.Server.Release.*.zip)
            github_release.assets.iter().find(|asset| {
                let lower = asset.name.to_ascii_lowercase();
                let is_other_os = lower.contains("win-")
                    || lower.contains("windows")
                    || lower.contains("macos")
                    || lower.contains("osx")
                    || lower.contains("darwin");
                Self::matches_release_name(&asset.name, release_name)
                    && Self::is_supported_archive(&lower)
                    && !is_other_os
            })
        } else {
            // Windows: select .zip asset excluding Linux/macOS builds
            github_release.assets.iter().find(|asset| {
                let lower = asset.name.to_ascii_lowercase();
                let is_non_windows = lower.contains("linux")
                    || lower.contains("macos")
                    || lower.contains("osx")
                    || lower.contains("darwin");
                Self::matches_release_name(&asset.name, release_name)
                    && lower.ends_with(".zip")
                    && !is_non_windows
            })
        }
    }

    pub fn uninstall_fika(&self) -> bool {
        let bepinex_plugins_path = self.install_dir.join("BepInEx").join("plugins");
        let bepinex_config_path = self.install_dir.join("BepInEx").join("config");
        let spt_user_mods_path = self.install_dir.join("SPT").join("user").join("mods");
        let spt_runtime_mods_path = self
            .install_dir
            .join("SPT_Runtime")
            .join("user")
            .join("mods");

        let files_to_delete: [PathBuf; 9] = [
            bepinex_plugins_path.join("Fika"),
            bepinex_config_path.join("com.fika.core.cfg"),
            bepinex_config_path.join("com.fika.headless.cfg"),
            spt_user_mods_path.join("fika-server"),
            spt_runtime_mods_path.join("fika-server"),
            self.install_dir.join("HeadlessConfig.json"),
            self.install_dir.join("FikaHeadlessManager.exe"),
            self.install_dir.join("FikaHeadlessManager"),
            self.install_dir.join("FikaInstallerTemp"),
        ];

        for target in &files_to_delete {
            let name = target
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();

            if target.is_file() {
                Logger::log(&format!("Removing {name}..."));
                if let Err(err) = fs::remove_file(target) {
                    Logger::error_confirm(
                        &format!("An error occurred while uninstalling Fika: {err}"),
                        true,
                    );
                    return false;
                }
            }

            if target.is_dir() {
                Logger::log(&format!("Removing {name}..."));
                if let Err(err) = fs::remove_dir_all(target) {
                    Logger::error_confirm(
                        &format!("An error occurred while uninstalling Fika: {err}"),
                        true,
                    );
                    return false;
                }
            }
        }

        true
    }

    pub fn get_compatible_eft_version_from_release(
        &self,
        github_release: &GitHubRelease,
    ) -> Option<String> {
        static COMPAT_REGEX: OnceLock<Regex> = OnceLock::new();
        let re = COMPAT_REGEX
            .get_or_init(|| Regex::new(r"(?i)Compatible with EFT ([\d.]+)").expect("valid regex"));

        re.captures(&github_release.body)
            .and_then(|caps| caps.get(1))
            .map(|m| m.as_str().trim_end_matches('.').to_string())
    }

    fn get_eft_version(&self) -> Option<String> {
        let eft_exe_path = self.install_dir.join(EftConstants::GAME_EXE_NAME);
        if eft_exe_path.is_file() {
            PeUtils::get_file_version(&eft_exe_path)
        } else {
            None
        }
    }

    fn download_release(&self, asset: &GitHubAsset, output_dir: &Path) -> bool {
        Logger::log(&format!("Downloading {}...", asset.name));
        let output_path = output_dir.join(&asset.name);
        FileUtils::download_file(&asset.browser_download_url, &output_path, Logger::is_interactive())
    }

    fn extract_release(&self, release_path: &Path, output_dir: &Path) -> bool {
        let file_name = release_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        Logger::log(&format!("Extracting {file_name}..."));
        FileUtils::extract_archive(release_path, output_dir)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_compatible_eft_version_from_release_body() {
        let installer = FikaInstaller::new(Path::new("."));
        let release = GitHubRelease {
            name: "Fika Headless 1.5.4".to_string(),
            tag_name: "v1.5.4".to_string(),
            body: "Compatible with EFT 0.16.9.40743\nCleaned up references\nRemoved custom GC"
                .to_string(),
            draft: false,
            prerelease: false,
            assets: vec![],
        };
        assert_eq!(
            installer.get_compatible_eft_version_from_release(&release),
            Some("0.16.9.40743".to_string())
        );
    }

    #[test]
    fn selects_matching_eft_version_release_from_list() {
        let installer = FikaInstaller::new(Path::new("."));
        let releases = vec![
            GitHubRelease {
                name: "Fika Headless 2.0.0".to_string(),
                tag_name: "v2.0.0".to_string(),
                body: "# Compatible with EFT 1.3.5.48982\n- Updated to SPT 5.0.0".to_string(),
                draft: false,
                prerelease: false,
                assets: vec![],
            },
            GitHubRelease {
                name: "Fika Headless 1.5.4".to_string(),
                tag_name: "v1.5.4".to_string(),
                body: "Compatible with EFT 0.16.9.40743\nCleaned up references".to_string(),
                draft: false,
                prerelease: false,
                assets: vec![],
            },
        ];

        assert_eq!(
            installer
                .select_compatible_release(&releases, Some("0.16.9.40743"))
                .unwrap()
                .name,
            "Fika Headless 1.5.4"
        );
        assert_eq!(
            installer
                .select_compatible_release(&releases, Some("1.3.5.48982"))
                .unwrap()
                .name,
            "Fika Headless 2.0.0"
        );
        assert!(
            installer
                .select_compatible_release(&releases, Some("0.15.0.0.10000"))
                .is_err()
        );
        // Must refuse to silently pick latest when EFT version couldn't be determined.
        assert!(installer.select_compatible_release(&releases, None).is_err());

        // Repos without EFT tags (e.g. Fika-Headless-Manager) fall back to newest non-draft release.
        let tools = vec![
            GitHubRelease {
                name: "Fika Headless Manager 1.5.1".to_string(),
                tag_name: "v1.5.1".to_string(),
                body: String::new(),
                draft: false,
                prerelease: false,
                assets: vec![],
            },
            GitHubRelease {
                name: "Fika Headless Manager 1.5.0".to_string(),
                tag_name: "v1.5.0".to_string(),
                body: "- Updated for SPT `4.1.3`".to_string(),
                draft: false,
                prerelease: false,
                assets: vec![],
            },
        ];
        assert_eq!(
            installer
                .select_compatible_release(&tools, Some("0.16.9.40743"))
                .unwrap()
                .name,
            "Fika Headless Manager 1.5.1"
        );
    }

    #[test]
    fn selects_linux_tar_gz_or_fallback_zip_appropriately() {
        let manager_release = GitHubRelease {
            name: "Fika Headless Manager 1.5.1".to_string(),
            tag_name: "1.5.1".to_string(),
            body: String::new(),
            draft: false,
            prerelease: false,
            assets: vec![
                GitHubAsset {
                    name: "Fika Headless Manager 1.5.1-linux-x64.tar.gz".to_string(),
                    browser_download_url: "https://example.com/linux.tar.gz".to_string(),
                },
                GitHubAsset {
                    name: "Fika Headless Manager 1.5.1.zip".to_string(),
                    browser_download_url: "https://example.com/win.zip".to_string(),
                },
            ],
        };

        let linux_pick =
            FikaInstaller::select_release_asset(&manager_release, "Fika.Headless.Manager", true)
                .expect("linux asset");
        assert_eq!(
            linux_pick.name,
            "Fika Headless Manager 1.5.1-linux-x64.tar.gz"
        );

        let win_pick =
            FikaInstaller::select_release_asset(&manager_release, "Fika.Headless.Manager", false)
                .expect("windows asset");
        assert_eq!(win_pick.name, "Fika Headless Manager 1.5.1.zip");

        let server_release = GitHubRelease {
            name: "Fika Server 1.2.3".to_string(),
            tag_name: "1.2.3".to_string(),
            body: String::new(),
            draft: false,
            prerelease: false,
            assets: vec![GitHubAsset {
                name: "Fika.Server.Release.1.2.3.zip".to_string(),
                browser_download_url: "https://example.com/server.zip".to_string(),
            }],
        };

        assert_eq!(
            FikaInstaller::select_release_asset(&server_release, "Fika.Server", true)
                .unwrap()
                .name,
            "Fika.Server.Release.1.2.3.zip"
        );
        assert_eq!(
            FikaInstaller::select_release_asset(&server_release, "Fika.Server", false)
                .unwrap()
                .name,
            "Fika.Server.Release.1.2.3.zip"
        );
    }
}
