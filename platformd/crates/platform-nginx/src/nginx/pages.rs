use crate::protocol::Options;
use serde::Deserialize;
use std::path::{Path, PathBuf};

const MAX_PAGE_BYTES: u64 = 512 * 1024;
const DEFAULT_BRAND_NAME: &str = "platformd";
const DEFAULT_CONSOLE_URL: &str = "/";

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct PageBranding {
    pub name: String,
    pub console_url: String,
    pub support_url: String,
    pub error_pages_dir: Option<PathBuf>,
}

impl Default for PageBranding {
    fn default() -> Self {
        PageBranding {
            name: DEFAULT_BRAND_NAME.to_string(),
            console_url: DEFAULT_CONSOLE_URL.to_string(),
            support_url: String::new(),
            error_pages_dir: None,
        }
    }
}

impl PageBranding {
    pub fn load(options: &Options) -> Self {
        let mut branding = PageBranding {
            error_pages_dir: options.pages_dir.clone(),
            ..PageBranding::default()
        };
        if let Some(path) = options.branding_file.as_deref() {
            if let Ok(raw) = std::fs::read_to_string(path) {
                if let Ok(parsed) = serde_json::from_str::<PageBranding>(&raw) {
                    if !parsed.name.trim().is_empty() {
                        branding.name = parsed.name.trim().to_string();
                    }
                    if safe_url(&parsed.console_url) {
                        branding.console_url = parsed.console_url.trim().to_string();
                    }
                    if parsed.support_url.trim().is_empty() || safe_url(&parsed.support_url) {
                        branding.support_url = parsed.support_url.trim().to_string();
                    }
                    if parsed.error_pages_dir.is_some() {
                        branding.error_pages_dir = parsed.error_pages_dir;
                    }
                }
            }
        }
        if branding.console_url == "/" {
            if let Some(host) = options.console_host.as_deref() {
                branding.console_url = format!("https://{host}");
            }
        }
        branding
    }
}

fn safe_url(raw: &str) -> bool {
    let trimmed = raw.trim();
    trimmed == "/"
        || ((trimmed.starts_with("https://") || trimmed.starts_with("http://"))
            && !trimmed.chars().any(char::is_whitespace)
            && !trimmed.chars().any(char::is_control))
}

fn escape_html(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn substitute(template: &str, branding: &PageBranding) -> String {
    let name = escape_html(&branding.name);
    let console_url = escape_html(&branding.console_url);
    let support_url = if branding.support_url.is_empty() {
        "#".to_string()
    } else {
        escape_html(&branding.support_url)
    };
    let support_display = if branding.support_url.is_empty() {
        "display:none"
    } else {
        ""
    };
    template
        .replace("{{BRAND_NAME}}", &name)
        .replace("{{CONSOLE_URL}}", &console_url)
        .replace("{{SUPPORT_URL}}", &support_url)
        .replace("{{SUPPORT_DISPLAY}}", support_display)
}

fn read_override(dir: &Path, filename: &str) -> Option<String> {
    let path = dir.join(filename);
    let meta = std::fs::metadata(&path).ok()?;
    if !meta.is_file() || meta.len() > MAX_PAGE_BYTES {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

pub fn render_pages(branding: &PageBranding) -> (String, String, String) {
    let waking = branding
        .error_pages_dir
        .as_deref()
        .and_then(|dir| read_override(dir, "waking.html"))
        .unwrap_or_else(|| substitute(super::WAKING_PAGE, branding));
    let not_found = branding
        .error_pages_dir
        .as_deref()
        .and_then(|dir| read_override(dir, "404.html"))
        .unwrap_or_else(|| substitute(super::NOT_FOUND_PAGE, branding));
    let server_error = branding
        .error_pages_dir
        .as_deref()
        .and_then(|dir| read_override(dir, "500.html"))
        .unwrap_or_else(|| substitute(super::SERVER_ERROR_PAGE, branding));
    (waking, not_found, server_error)
}
