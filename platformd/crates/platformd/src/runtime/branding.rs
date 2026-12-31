mod assets;

use crate::runtime::config::Config;
pub(crate) use assets::stamp_file;
use assets::{branding_dir, validation_paths};
pub use assets::{
    nginx_branding_file, read_custom_css, read_custom_landing, read_favicon, read_logo,
    remove_uploaded_asset, stage_uploaded_asset, AssetData, AssetKind, FileStamp, StagedAsset,
    MAX_CSS_BYTES, MAX_FAVICON_BYTES, MAX_HTML_BYTES, MAX_LOGO_BYTES,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const DEFAULT_BRAND_NAME: &str = "platformd";

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RootMode {
    #[default]
    Landing,
    Login,
    Custom,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct BrandingConfig {
    pub name: String,
    pub root_mode: RootMode,
    pub custom_landing_path: Option<PathBuf>,
    pub custom_landing_url: Option<String>,
    pub logo_path: Option<PathBuf>,
    pub favicon_path: Option<PathBuf>,
    pub accent_color: Option<String>,
    pub custom_css_path: Option<PathBuf>,
    pub support_url: Option<String>,
    pub footer_text: Option<String>,
    pub show_powered_by: bool,
    pub error_pages_dir: Option<PathBuf>,
}

impl Default for BrandingConfig {
    fn default() -> Self {
        BrandingConfig {
            name: DEFAULT_BRAND_NAME.to_string(),
            root_mode: RootMode::Landing,
            custom_landing_path: None,
            custom_landing_url: None,
            logo_path: None,
            favicon_path: None,
            accent_color: None,
            custom_css_path: None,
            support_url: None,
            footer_text: None,
            show_powered_by: true,
            error_pages_dir: None,
        }
    }
}

pub fn validate_branding(branding: &mut BrandingConfig, errors: &mut BTreeMap<String, String>) {
    branding.name = branding.name.trim().to_string();
    if branding.name.is_empty() {
        branding.name = DEFAULT_BRAND_NAME.to_string();
    } else if branding.name.chars().count() > 64 || branding.name.chars().any(char::is_control) {
        errors.insert(
            "branding.name".into(),
            "must be 1 to 64 printable characters".into(),
        );
    }

    clean_opt_path(&mut branding.custom_landing_path);
    clean_opt_string(&mut branding.custom_landing_url);
    clean_opt_path(&mut branding.logo_path);
    clean_opt_path(&mut branding.favicon_path);
    clean_opt_string(&mut branding.accent_color);
    clean_opt_path(&mut branding.custom_css_path);
    clean_opt_string(&mut branding.support_url);
    clean_opt_string(&mut branding.footer_text);
    clean_opt_path(&mut branding.error_pages_dir);

    if let Some(color) = branding.accent_color.as_mut() {
        if is_valid_hex_color(color) {
            color.make_ascii_lowercase();
        } else {
            errors.insert(
                "branding.accent_color".into(),
                "must be a #RRGGBB hex color (e.g. #2563eb)".into(),
            );
        }
    }
    if let Some(url) = branding.support_url.as_deref() {
        if !is_valid_http_url(url) {
            errors.insert(
                "branding.support_url".into(),
                "must be an http:// or https:// URL without spaces (max 512 chars)".into(),
            );
        }
    }
    if let Some(url) = branding.custom_landing_url.as_deref() {
        if !is_valid_http_url(url) {
            errors.insert(
                "branding.custom_landing_url".into(),
                "must be an http:// or https:// URL without spaces (max 512 chars)".into(),
            );
        }
    }
    if branding.root_mode == RootMode::Custom
        && branding.custom_landing_path.is_none()
        && branding.custom_landing_url.is_none()
    {
        errors.insert(
            "branding.root_mode".into(),
            "custom root mode requires a custom landing HTML path or redirect URL".into(),
        );
    }
    if let Some(footer) = branding.footer_text.as_deref() {
        if footer.chars().count() > 160 || footer.chars().any(char::is_control) {
            errors.insert(
                "branding.footer_text".into(),
                "must be at most 160 printable characters".into(),
            );
        }
    }
}

fn clean_opt_string(slot: &mut Option<String>) {
    *slot = slot
        .take()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
}

fn clean_opt_path(slot: &mut Option<PathBuf>) {
    *slot = slot.take().filter(|p| !p.as_os_str().is_empty());
}

fn is_valid_http_url(raw: &str) -> bool {
    (raw.starts_with("http://") || raw.starts_with("https://"))
        && raw.len() <= 512
        && !raw
            .bytes()
            .any(|b| b.is_ascii_whitespace() || b < 0x20 || b == 0x7f)
}

fn is_valid_hex_color(raw: &str) -> bool {
    raw.len() == 7 && raw.starts_with('#') && raw.bytes().skip(1).all(|b| b.is_ascii_hexdigit())
}

pub fn resolve_path(home: &Path, path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        home.join(path)
    }
}

pub fn resolve_allowed_path(home: &Path, path: &Path) -> Option<PathBuf> {
    let target = std::fs::canonicalize(resolve_path(home, path)).ok()?;
    for root in [branding_dir(home), home.join("custom")] {
        let Ok(canonical_root) = std::fs::canonicalize(&root) else {
            continue;
        };
        if target.starts_with(&canonical_root) {
            return Some(target);
        }
    }
    None
}

pub fn validate_branding_paths(
    home: &Path,
    branding: &mut BrandingConfig,
) -> BTreeMap<String, String> {
    validation_paths(home, branding)
}

pub fn detected_error_pages(home: &Path, branding: &BrandingConfig) -> Vec<&'static str> {
    let Some(dir) = branding.error_pages_dir.as_deref() else {
        return Vec::new();
    };
    let Some(resolved) = resolve_allowed_path(home, dir) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for file in ["waking.html", "404.html", "500.html"] {
        if resolve_allowed_path(home, &resolved.join(file)).is_some() {
            found.push(file);
        }
    }
    found
}

pub fn write_nginx_branding_file(home: &Path, config: &Config) -> Result<(), String> {
    let console_url = config
        .api
        .public_url
        .clone()
        .or_else(|| {
            config
                .ingress
                .console_host
                .as_deref()
                .map(|host| format!("https://{host}"))
        })
        .unwrap_or_else(|| "/".to_string());
    let mut page_error = None;
    let error_pages_dir = match config.branding.error_pages_dir.as_deref() {
        Some(dir) => {
            if let Some(resolved) = resolve_allowed_path(home, dir) {
                Some(resolved)
            } else {
                page_error = Some(format!(
                    "branding error_pages_dir {} is outside allowed branding directories",
                    dir.display()
                ));
                None
            }
        }
        None => None,
    };
    let mut payload = serde_json::Map::new();
    payload.insert("name".into(), serde_json::json!(config.branding.name));
    payload.insert("console_url".into(), serde_json::json!(console_url));
    payload.insert(
        "support_url".into(),
        serde_json::json!(config.branding.support_url.as_deref().unwrap_or("")),
    );
    if let Some(dir) = error_pages_dir {
        payload.insert("error_pages_dir".into(), serde_json::json!(dir));
    }
    let path = nginx_branding_file(home);
    let body = serde_json::to_vec_pretty(&payload).map_err(|e| e.to_string())?;
    crate::runtime::atomic::write_atomic(&path, &body)
        .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    if let Some(error) = page_error {
        return Err(error);
    }
    Ok(())
}

pub fn branding_changed_for_nginx(before: &Config, after: &Config) -> bool {
    before.branding.name != after.branding.name
        || before.branding.support_url != after.branding.support_url
        || before.branding.error_pages_dir != after.branding.error_pages_dir
        || before.api.public_url != after.api.public_url
}

#[derive(Debug, Clone, PartialEq)]
pub struct NginxPublication {
    pub routes: Vec<platform_domain::Route>,
    pub pages_key: String,
}

pub fn pages_key(config: &Config) -> String {
    serde_json::to_string(&(
        &config.branding.name,
        &config.branding.support_url,
        &config.branding.error_pages_dir,
        &config.api.public_url,
    ))
    .unwrap_or_default()
}
