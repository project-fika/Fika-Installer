#[derive(Debug, Clone, Copy)]
pub struct FikaRelease {
    pub name: &'static str,
    pub url: &'static str,
}

impl FikaRelease {
    pub const fn new(name: &'static str, url: &'static str) -> Self {
        Self { name, url }
    }
}
