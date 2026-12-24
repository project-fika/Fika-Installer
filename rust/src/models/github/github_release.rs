use serde::Deserialize;

use crate::models::github::github_asset::GitHubAsset;

#[derive(Debug, Clone, Default, Deserialize)]
pub struct GitHubRelease {
    #[serde(rename = "name", default)]
    pub name: String,

    #[serde(rename = "tag_name", default)]
    #[allow(dead_code)]
    pub tag_name: String,

    #[serde(rename = "body", default)]
    pub body: String,

    #[serde(rename = "draft", default)]
    pub draft: bool,

    #[serde(rename = "prerelease", default)]
    pub prerelease: bool,

    #[serde(rename = "assets", default)]
    pub assets: Vec<GitHubAsset>,
}
