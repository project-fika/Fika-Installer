use serde::Deserialize;

#[derive(Debug, Clone, Default, Deserialize)]
pub struct CreateHeadlessProfileResponse {
    #[serde(rename = "id", default)]
    pub id: String,
}
