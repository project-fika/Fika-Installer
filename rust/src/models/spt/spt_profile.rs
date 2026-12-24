#[derive(Debug, Clone)]
pub struct SptProfile {
    pub profile_id: String,
    #[allow(dead_code)]
    pub name: String,
    pub headless: bool,
}

impl SptProfile {
    pub fn new(profile_id: String, name: String, headless: bool) -> Self {
        Self {
            profile_id,
            name,
            headless,
        }
    }
}
