use serde::Deserialize;

#[derive(Debug, Clone, Default, Deserialize)]
pub struct GitHubAsset {
    #[serde(rename = "name", default)]
    pub name: String,

    #[serde(rename = "browser_download_url", default)]
    pub browser_download_url: String,
}
