use std::fs;
use std::path::Path;

use pelite::PeFile;
use pelite::resources::version_info::Language;

pub struct PeUtils;

impl PeUtils {
    /// Extracts the `FileVersion` metadata from a Windows PE executable (`.exe` / `.dll`),
    /// working identically on both Windows and Linux (Wine/Proton installations).
    pub fn get_file_version(exe_path: &Path) -> Option<String> {
        let bytes = fs::read(exe_path).ok()?;
        let pe = PeFile::from_bytes(&bytes).ok()?;
        let resources = pe.resources().ok()?;
        let version_info = resources.version_info().ok()?;

        // Prefer StringFileInfo["FileVersion"], matching .NET FileVersionInfo.FileVersion
        let langs: Vec<Language> = version_info.translation().to_vec();
        for lang in langs {
            let mut found: Option<String> = None;
            version_info.strings(lang, |key, value| {
                if found.is_none() && key.eq_ignore_ascii_case("FileVersion") {
                    let trimmed = value.trim_matches(|c: char| c == '\0' || c.is_whitespace());
                    if !trimmed.is_empty() {
                        found = Some(trimmed.to_string());
                    }
                }
            });
            if found.is_some() {
                return found;
            }
        }

        // Fallback to VS_FIXEDFILEINFO dwFileVersion
        if let Some(fixed) = version_info.fixed() {
            let v = fixed.dwFileVersion;
            return Some(format!("{}.{}.{}.{}", v.Major, v.Minor, v.Patch, v.Build));
        }

        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_none_for_non_pe_files() {
        let temp = std::env::temp_dir().join(format!("fika_non_pe_{}.exe", std::process::id()));
        fs::write(&temp, b"not a pe executable").unwrap();
        assert_eq!(PeUtils::get_file_version(&temp), None);
        let _ = fs::remove_file(&temp);
    }

    #[cfg(windows)]
    #[test]
    fn reads_version_from_windows_system_binary() {
        let kernel32 = Path::new(r"C:\Windows\System32\kernel32.dll");
        if kernel32.is_file() {
            let ver = PeUtils::get_file_version(kernel32);
            assert!(ver.is_some_and(|v| !v.is_empty()));
        }
    }
}
