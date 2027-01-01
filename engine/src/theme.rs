use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{EngineError, Result};
use crate::grid::{Direction, GridSizeSpec};
use crate::ini::IniDocument;
use crate::ir::{
    FetchSourceConfig, Permissions, ThemeManifest, ThemeVariant, WidgetConfig, WinApiSourceConfig,
};
use crate::kdl::{KdlNode, parse_kdl};

#[derive(Debug, Clone)]
pub struct WidgetPackage {
    pub config: WidgetConfig,
    pub layout: KdlNode,
}

#[derive(Debug, Clone)]
pub struct ThemePackage {
    pub manifest: ThemeManifest,
    pub widgets: Vec<WidgetPackage>,
}

pub fn load_theme(theme_dir: impl AsRef<Path>) -> Result<ThemePackage> {
    let root = theme_dir.as_ref().to_path_buf();
    if !root.is_dir() {
        return Err(EngineError::Validation(format!(
            "Theme path '{}' must be a directory (widgets are always shipped as a theme folder)",
            root.display()
        )));
    }

    let manifest_path = root.join("theme.ini");
    let manifest_text = read_file(&manifest_path)?;
    let manifest_ini = IniDocument::parse(&manifest_text)?;
    let manifest = parse_theme_manifest(&manifest_ini, &root)?;

    let mut widgets = Vec::new();
    let entries = fs::read_dir(&root).map_err(|e| EngineError::Io {
        path: root.clone(),
        message: e.to_string(),
    })?;

    for entry in entries {
        let entry = entry.map_err(|e| EngineError::Io {
            path: root.clone(),
            message: e.to_string(),
        })?;
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let cfg_path = path.join("config.ini");
        let layout_path = path.join("layout.kdl");
        if cfg_path.is_file() && layout_path.is_file() {
            let pkg = load_widget(&path, &manifest.permissions)?;
            widgets.push(pkg);
        }
    }

    if widgets.is_empty() {
        return Err(EngineError::Validation(format!(
            "Theme '{}' contains no valid widgets (each widget folder needs config.ini and layout.kdl)",
            manifest.id
        )));
    }

    widgets.sort_by(|a, b| a.config.id.cmp(&b.config.id));
    Ok(ThemePackage { manifest, widgets })
}

fn parse_theme_manifest(ini: &IniDocument, root: &Path) -> Result<ThemeManifest> {
    let id = ini
        .get("theme", "id")
        .ok_or_else(|| EngineError::Validation("theme.ini missing [theme] id".into()))?
        .to_string();
    let name = ini.get("theme", "name").unwrap_or(&id).to_string();
    let author = ini.get("theme", "author").unwrap_or("Unknown").to_string();
    let description = ini.get("theme", "description").unwrap_or("").to_string();
    let variant = match ini
        .get("theme", "variant")
        .unwrap_or("light")
        .to_ascii_lowercase()
        .as_str()
    {
        "dark" => ThemeVariant::Dark,
        "light" => ThemeVariant::Light,
        other => {
            return Err(EngineError::Validation(format!(
                "Invalid [theme] variant '{}'; expected 'light' or 'dark'",
                other
            )));
        }
    };

    let fetch_hosts = split_csv(ini.get("permissions", "fetch").unwrap_or(""));
    let winapi_providers = split_csv(ini.get("permissions", "winapi").unwrap_or(""));

    let vars = ini
        .section("vars")
        .map(|s| s.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default();

    Ok(ThemeManifest {
        id,
        name,
        author,
        description,
        variant,
        permissions: Permissions {
            fetch_hosts,
            winapi_providers,
        },
        vars,
        root_dir: root.to_path_buf(),
    })
}

fn load_widget(dir: &Path, permissions: &Permissions) -> Result<WidgetPackage> {
    let cfg_path = dir.join("config.ini");
    let layout_path = dir.join("layout.kdl");

    let cfg_text = read_file(&cfg_path)?;
    let cfg_ini = IniDocument::parse(&cfg_text)?;

    let id = cfg_ini
        .get("widget", "id")
        .or_else(|| dir.file_name().and_then(|n| n.to_str()))
        .ok_or_else(|| EngineError::Validation("widget config.ini missing id".into()))?
        .to_string();
    let name = cfg_ini.get("widget", "name").unwrap_or(&id).to_string();

    let raw_size = cfg_ini
        .get("widget", "size")
        .ok_or_else(|| EngineError::Validation(format!("widget '{}' missing [widget] size", id)))?;
    let size_spec = GridSizeSpec::parse(raw_size)?;
    let direction = match cfg_ini.get("widget", "direction") {
        Some(raw) => Some(Direction::parse(raw)?),
        None => None,
    };
    let size = size_spec.resolve(direction)?;

    let refresh_secs = cfg_ini
        .get("widget", "refresh")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(60);

    let vars: HashMap<String, String> = cfg_ini
        .section("vars")
        .map(|s| s.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default();

    let mut fetch_sources = Vec::new();
    for (src_name, sec) in cfg_ini.sections_with_prefix("fetch.") {
        let Some(url) = sec.get("url") else {
            return Err(EngineError::Validation(format!(
                "widget '{}' [fetch.{}] missing url",
                id, src_name
            )));
        };
        if let Some(host) = extract_host(url) {
            if !permissions.allows_host(host) {
                return Err(EngineError::PermissionDenied(format!(
                    "widget '{}' fetch host '{}' is not declared in theme.ini [permissions]",
                    id, host
                )));
            }
        }
        let interval_secs = sec
            .get("interval")
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(300);
        let method = sec
            .get("method")
            .map(|m| m.to_ascii_uppercase())
            .unwrap_or_else(|| "GET".to_string());
        fetch_sources.push(FetchSourceConfig {
            name: src_name.to_string(),
            url: url.clone(),
            interval_secs,
            method,
        });
    }

    let mut winapi_sources = Vec::new();
    for (src_name, sec) in cfg_ini.sections_with_prefix("winapi.") {
        let provider = sec
            .get("provider")
            .cloned()
            .unwrap_or_else(|| src_name.to_string());
        if !permissions.allows_winapi(&provider) {
            return Err(EngineError::PermissionDenied(format!(
                "widget '{}' winapi provider '{}' is not declared in theme.ini [permissions]",
                id, provider
            )));
        }
        winapi_sources.push(WinApiSourceConfig {
            name: src_name.to_string(),
            provider,
        });
    }

    let layout_text = read_file(&layout_path)?;
    let nodes = parse_kdl(&layout_text)?;
    let layout = nodes
        .into_iter()
        .find(|n| n.name == "widget")
        .ok_or_else(|| {
            EngineError::Validation(format!("widget '{}' layout.kdl must have a root 'widget' node", id))
        })?;

    // Validate root margin rule eagerly on load
    for (k, _) in &layout.props {
        let kl = k.to_ascii_lowercase();
        if matches!(
            kl.as_str(),
            "margin" | "margin-top" | "margin-right" | "margin-bottom" | "margin-left"
        ) {
            return Err(EngineError::RootMarginForbidden(k.clone()));
        }
    }

    Ok(WidgetPackage {
        config: WidgetConfig {
            id,
            name,
            size,
            refresh_secs,
            vars,
            fetch_sources,
            winapi_sources,
            dir: dir.to_path_buf(),
        },
        layout,
    })
}

fn split_csv(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}

fn extract_host(url: &str) -> Option<&str> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let host_port = rest.split('/').next()?;
    let host = host_port.split(':').next()?;
    if host.is_empty() { None } else { Some(host) }
}

fn read_file(path: &PathBuf) -> Result<String> {
    fs::read_to_string(path).map_err(|e| EngineError::Io {
        path: path.clone(),
        message: e.to_string(),
    })
}
