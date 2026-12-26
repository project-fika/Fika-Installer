use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallMethod {
    HardCopy,
    Symlink,
}

impl InstallMethod {
    pub const ALL: [InstallMethod; 2] = [InstallMethod::HardCopy, InstallMethod::Symlink];

    pub fn as_str(self) -> &'static str {
        match self {
            InstallMethod::HardCopy => "HardCopy",
            InstallMethod::Symlink => "Symlink",
        }
    }
}

impl fmt::Display for InstallMethod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for InstallMethod {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.eq_ignore_ascii_case("HardCopy") {
            Ok(InstallMethod::HardCopy)
        } else if s.eq_ignore_ascii_case("Symlink") {
            Ok(InstallMethod::Symlink)
        } else {
            Err(())
        }
    }
}
