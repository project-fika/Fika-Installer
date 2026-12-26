use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::models::fika::fika_release::FikaRelease;

pub struct Installer;

impl Installer {
    pub const VERSION_STRING: &'static str =
        concat!("Fika Installer v", env!("CARGO_PKG_VERSION"));

    pub fn current_dir() -> &'static Path {
        static CURRENT_DIR: OnceLock<PathBuf> = OnceLock::new();
        CURRENT_DIR
            .get_or_init(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
            .as_path()
    }

    pub fn temp_dir() -> PathBuf {
        Self::current_dir().join("FikaInstallerTemp")
    }

    pub fn fika_core_path(install_dir: &Path) -> PathBuf {
        install_dir
            .join("BepInEx")
            .join("plugins")
            .join("Fika")
            .join("Fika.Core.dll")
    }

    pub fn fika_headless_path(install_dir: &Path) -> PathBuf {
        install_dir
            .join("BepInEx")
            .join("plugins")
            .join("Fika")
            .join("Fika.Headless.dll")
    }
}

pub struct FikaReleaseLists;

impl FikaReleaseLists {
    const FIKA_CORE_RELEASE: FikaRelease = FikaRelease::new(
        "Fika.Release",
        "https://api.github.com/repos/project-fika/Fika-Plugin/releases?per_page=25",
    );
    const FIKA_HEADLESS_RELEASE: FikaRelease = FikaRelease::new(
        "Fika.Headless",
        "https://api.github.com/repos/project-fika/Fika-Headless/releases?per_page=25",
    );
    const FIKA_SERVER_RELEASE: FikaRelease = FikaRelease::new(
        "Fika.Server",
        "https://api.github.com/repos/project-fika/Fika-Server-CSharp/releases?per_page=25",
    );
    const FIKA_HEADLESS_MANAGER_RELEASE: FikaRelease = FikaRelease::new(
        "Fika.Headless.Manager",
        "https://api.github.com/repos/project-fika/Fika-Headless-Manager/releases?per_page=25",
    );

    pub const STANDARD_FIKA: &'static [FikaRelease] =
        &[Self::FIKA_CORE_RELEASE, Self::FIKA_SERVER_RELEASE];

    pub const HEADLESS_FIKA: &'static [FikaRelease] = &[
        Self::FIKA_CORE_RELEASE,
        Self::FIKA_HEADLESS_RELEASE,
        Self::FIKA_HEADLESS_MANAGER_RELEASE,
    ];
}

pub struct SptConstants;

impl SptConstants {
    pub const SERVER_EXE_NAME: &'static str = "SPT.Server.exe";
    pub const LAUNCHER_EXE_NAME: &'static str = "SPT.Launcher.exe";
    pub const LINUX_SERVER_EXE_NAME: &'static str = "SPT.Server.Linux";
    pub const LINUX_SERVER_ALT_NAME: &'static str = "SPT.Server";
    pub const LINUX_LAUNCHER_EXE_NAME: &'static str = "SPT.Launcher.Linux";
    pub const LINUX_LAUNCHER_ALT_NAME: &'static str = "SPT.Launcher";
}

pub struct EftConstants;

impl EftConstants {
    pub const GAME_EXE_NAME: &'static str = "EscapeFromTarkov.exe";
}
