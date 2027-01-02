use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::grid::ResolvedSize;
use crate::style::ResolvedStyle;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeVariant {
    #[default]
    Light,
    Dark,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Permissions {
    pub fetch_hosts: Vec<String>,
    pub winapi_providers: Vec<String>,
}

impl Permissions {
    pub fn allows_host(&self, host: &str) -> bool {
        let host_l = host.to_ascii_lowercase();
        self.fetch_hosts.iter().any(|allowed| {
            let a = allowed.to_ascii_lowercase();
            a == "*" || a == host_l || host_l.ends_with(&format!(".{}", a))
        })
    }

    pub fn allows_winapi(&self, provider: &str) -> bool {
        let p = provider.to_ascii_lowercase();
        self.winapi_providers
            .iter()
            .any(|allowed| allowed.eq_ignore_ascii_case("*") || allowed.eq_ignore_ascii_case(&p))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeManifest {
    pub id: String,
    pub name: String,
    pub author: String,
    pub description: String,
    pub variant: ThemeVariant,
    pub permissions: Permissions,
    pub vars: HashMap<String, String>,
    pub root_dir: PathBuf,
    #[serde(default)]
    pub font_files: Vec<PathBuf>,
    /// Maps relative/normalized font file paths (and `[fonts]` aliases) to extracted OpenType family names.
    #[serde(default)]
    pub font_families: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FetchSourceConfig {
    pub name: String,
    pub url: String,
    pub interval_secs: u64,
    pub method: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WinApiSourceConfig {
    pub name: String,
    pub provider: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WidgetConfig {
    pub id: String,
    pub name: String,
    pub size: ResolvedSize,
    pub refresh_secs: u64,
    pub vars: HashMap<String, String>,
    pub fetch_sources: Vec<FetchSourceConfig>,
    pub winapi_sources: Vec<WinApiSourceConfig>,
    pub dir: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenderNode {
    pub kind: RenderNodeKind,
    pub style: ResolvedStyle,
    pub children: Vec<RenderNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RenderNodeKind {
    Container,
    Text(String),
    Image(PathBuf),
    Svg(PathBuf),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedWidget {
    pub id: String,
    pub name: String,
    pub size: ResolvedSize,
    pub variant: ThemeVariant,
    pub root: RenderNode,
}
