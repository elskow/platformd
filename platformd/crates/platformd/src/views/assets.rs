use std::sync::LazyLock;

const INDEX: &str = include_str!("../../console/dist/index.html");
const AUTH: &str = include_str!("../../console/dist/auth.html");
const LANDING: &str = include_str!("../../console/dist/landing.html");

#[derive(Clone, Copy, Debug)]
struct AssetEntry {
    name: &'static str,
    body: &'static [u8],
    gzip: Option<&'static [u8]>,
}

include!(concat!(env!("OUT_DIR"), "/console_files.rs"));

static BY_NAME: LazyLock<std::collections::HashMap<&'static str, AssetEntry>> =
    LazyLock::new(|| FILES.iter().map(|entry| (entry.name, *entry)).collect());

#[derive(Debug)]
pub struct Asset {
    pub body: &'static [u8],
    pub gzip: Option<&'static [u8]>,
    pub content_type: &'static str,
}

pub fn paths() -> impl Iterator<Item = &'static str> {
    FILES.iter().map(|entry| entry.name)
}

pub fn get(path: &str) -> Option<Asset> {
    get_name(path.strip_prefix("/assets/")?)
}

pub fn get_name(name: &str) -> Option<Asset> {
    if name.is_empty() || name.contains("..") || name.contains('/') {
        return None;
    }
    BY_NAME.get(name).map(|asset| Asset {
        body: asset.body,
        gzip: asset.gzip,
        content_type: content_type(name),
    })
}

pub fn index() -> &'static str {
    INDEX
}

pub fn auth() -> &'static str {
    AUTH
}

pub fn landing() -> &'static str {
    LANDING
}

fn content_type(name: &str) -> &'static str {
    match name.rsplit_once('.').map(|(_, ext)| ext) {
        Some("js" | "mjs") => "application/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("webm") => "video/webm",
        Some("json" | "map") => "application/json",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    }
}
