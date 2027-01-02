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

/// Returns the latest modification timestamp across `theme.ini` and all widget `config.ini` / `layout.kdl` files.
pub fn theme_last_modified(theme_dir: impl AsRef<Path>) -> Option<std::time::SystemTime> {
    let root = theme_dir.as_ref();
    let mut latest = fs::metadata(root.join("theme.ini"))
        .and_then(|m| m.modified())
        .ok();

    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_dir() {
                continue;
            }
            for fname in ["config.ini", "layout.kdl"] {
                if let Ok(mtime) = fs::metadata(p.join(fname)).and_then(|m| m.modified()) {
                    latest = Some(match latest {
                        Some(cur) if cur >= mtime => cur,
                        _ => mtime,
                    });
                }
            }
        }
    }
    latest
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
    let mut manifest = parse_theme_manifest(&manifest_ini, &root)?;
    register_dir_fonts(&root, &root.join("assets"), &mut manifest);

    // Register explicit `[fonts]` aliases in theme.ini (e.g. `clock = assets/Rhavens-Regular.otf`)
    if let Some(fonts_sec) = manifest_ini.section("fonts") {
        for (alias, rel_path) in fonts_sec {
            let full = resolve_font_path(&root, None, rel_path);
            register_single_font(&full, Some(alias.as_str()), Some(rel_path.as_str()), &mut manifest)?;
        }
    }
    let theme_var_fonts: Vec<String> = manifest
        .vars
        .values()
        .filter(|v| looks_like_font_file(v))
        .cloned()
        .collect();
    for rel_path in theme_var_fonts {
        let full = resolve_font_path(&root, None, &rel_path);
        if full.is_file() {
            let _ = register_single_font(&full, None, Some(rel_path.as_str()), &mut manifest);
        }
    }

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
            register_dir_fonts(&path, &path.join("assets"), &mut manifest);
            let pkg = load_widget(&path, &root, &mut manifest)?;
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
        font_files: Vec::new(),
        font_families: HashMap::new(),
    })
}

fn normalize_font_key(s: &str) -> String {
    s.trim().replace('\\', "/").to_ascii_lowercase()
}

fn resolve_font_path(theme_root: &Path, widget_dir: Option<&Path>, raw: &str) -> PathBuf {
    let candidate = Path::new(raw.trim());
    if candidate.is_absolute() && candidate.is_file() {
        return candidate.to_path_buf();
    }
    if let Some(wdir) = widget_dir {
        let wp = wdir.join(candidate);
        if wp.is_file() {
            return wp;
        }
    }
    let tp = theme_root.join(candidate);
    if tp.is_file() {
        return tp;
    }
    candidate.to_path_buf()
}

fn register_single_font(
    path: &Path,
    alias: Option<&str>,
    raw_ref: Option<&str>,
    manifest: &mut ThemeManifest,
) -> Result<String> {
    let (family, _) = crate::font::read_font_family_from_file(path)?;
    if !manifest.font_files.iter().any(|p| p == path) {
        manifest.font_files.push(path.to_path_buf());
    }
    manifest
        .font_families
        .insert(normalize_font_key(&path.to_string_lossy()), family.clone());
    if let Some(fname) = path.file_name().and_then(|n| n.to_str()) {
        manifest
            .font_families
            .insert(normalize_font_key(fname), family.clone());
        manifest
            .font_families
            .insert(normalize_font_key(&format!("assets/{}", fname)), family.clone());
    }
    if let Some(a) = alias {
        manifest
            .font_families
            .insert(normalize_font_key(a), family.clone());
    }
    if let Some(r) = raw_ref {
        manifest
            .font_families
            .insert(normalize_font_key(r), family.clone());
    }
    Ok(family)
}

fn register_dir_fonts(_base_dir: &Path, assets_dir: &Path, manifest: &mut ThemeManifest) {
    let Ok(entries) = fs::read_dir(assets_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file()
            && p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("otf") || ext.eq_ignore_ascii_case("ttf"))
        {
            let _ = register_single_font(&p, None, None, manifest);
        }
    }
}

fn collect_kdl_font_refs(node: &KdlNode, theme_root: &Path, widget_dir: &Path, manifest: &mut ThemeManifest) -> Result<()> {
    for (k, v) in &node.props {
        let kl = k.to_ascii_lowercase();
        if matches!(kl.as_str(), "font-file" | "font-src" | "font" | "font-family") {
            let trimmed = v.trim();
            // Skip template variables like `{theme.font}` here; their target file in `[vars]`/`[fonts]` or `assets/` is handled too.
            if !trimmed.contains('{') && looks_like_font_file(trimmed) {
                let full = resolve_font_path(theme_root, Some(widget_dir), trimmed);
                register_single_font(&full, None, Some(trimmed), manifest)?;
            }
        }
    }
    for child in &node.children {
        collect_kdl_font_refs(child, theme_root, widget_dir, manifest)?;
    }
    Ok(())
}

fn looks_like_font_file(s: &str) -> bool {
    let lower = s.trim().to_ascii_lowercase();
    lower.ends_with(".otf") || lower.ends_with(".ttf")
}

fn load_widget(dir: &Path, theme_root: &Path, manifest: &mut ThemeManifest) -> Result<WidgetPackage> {
    let permissions = &manifest.permissions;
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

    if let Some(fonts_sec) = cfg_ini.section("fonts") {
        for (alias, rel_path) in fonts_sec {
            let full = resolve_font_path(theme_root, Some(dir), rel_path);
            register_single_font(&full, Some(alias.as_str()), Some(rel_path.as_str()), manifest)?;
        }
    }
    for (_, val) in &vars {
        if looks_like_font_file(val) {
            let full = resolve_font_path(theme_root, Some(dir), val);
            if full.is_file() {
                let _ = register_single_font(&full, None, Some(val.as_str()), manifest);
            }
        }
    }

    let layout_text = read_file(&layout_path)?;
    let nodes = parse_kdl(&layout_text)?;
    let layout = nodes
        .into_iter()
        .find(|n| n.name == "widget")
        .ok_or_else(|| {
            EngineError::Validation(format!("widget '{}' layout.kdl must have a root 'widget' node", id))
        })?;

    collect_kdl_font_refs(&layout, theme_root, dir, manifest)?;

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
