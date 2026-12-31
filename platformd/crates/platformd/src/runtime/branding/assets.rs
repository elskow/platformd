use super::BrandingConfig;
use crate::runtime::config::STATE_DIR;
use bytes::Bytes;
use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

pub const MAX_LOGO_BYTES: usize = 512 * 1024;
pub const MAX_FAVICON_BYTES: usize = 128 * 1024;
pub const MAX_CSS_BYTES: usize = 512 * 1024;
pub const MAX_HTML_BYTES: usize = 512 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetKind {
    Logo,
    Favicon,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileStamp {
    pub len: u64,
    pub modified: Option<SystemTime>,
}

#[derive(Debug, Clone)]
pub struct AssetData {
    pub bytes: Bytes,
    pub content_type: &'static str,
    pub is_svg: bool,
    pub stamp: FileStamp,
}

#[derive(Debug)]
pub struct StagedAsset {
    temp_path: PathBuf,
    final_path: PathBuf,
    relative: PathBuf,
    dir: PathBuf,
    stem: &'static str,
    ext: &'static str,
}

impl StagedAsset {
    pub fn relative(&self) -> &Path {
        &self.relative
    }

    pub fn discard(self) {
        let _ = std::fs::remove_file(&self.temp_path);
    }

    pub fn commit(self) -> Result<(), String> {
        if let Err(error) = std::fs::rename(&self.temp_path, &self.final_path) {
            let _ = std::fs::remove_file(&self.temp_path);
            return Err(format!("cannot save branding asset: {error}"));
        }
        for old_ext in ["svg", "png", "webp", "ico"] {
            if old_ext != self.ext {
                let _ = std::fs::remove_file(self.dir.join(format!("{}.{old_ext}", self.stem)));
            }
        }
        Ok(())
    }
}

pub(super) fn branding_dir(home: &Path) -> PathBuf {
    home.join(STATE_DIR).join("branding")
}

pub fn nginx_branding_file(home: &Path) -> PathBuf {
    branding_dir(home).join("pages.json")
}

fn content_type_for_image(path: &Path, bytes: &[u8]) -> Option<(&'static str, bool)> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map_or_default(str::to_ascii_lowercase);
    if ext == "svg" {
        return Some(("image/svg+xml", true));
    }
    if ext == "png" || bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return Some(("image/png", false));
    }
    if ext == "webp" || (bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP") {
        return Some(("image/webp", false));
    }
    if ext == "ico" || bytes.starts_with(&[0x00, 0x00, 0x01, 0x00]) {
        return Some(("image/x-icon", false));
    }
    None
}

pub(crate) fn stamp_file(path: &Path) -> Option<FileStamp> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    Some(FileStamp {
        len: meta.len(),
        modified: meta.modified().ok(),
    })
}

fn read_capped(path: &Path, limit: usize) -> Option<(FileStamp, Bytes)> {
    let file = std::fs::File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() {
        return None;
    }
    let limit64 = u64::try_from(limit).ok()?;
    if meta.len() > limit64 {
        return None;
    }
    let stamp = FileStamp {
        len: meta.len(),
        modified: meta.modified().ok(),
    };
    let capacity = usize::try_from(meta.len().min(limit64)).ok()?;
    let mut bytes = Vec::with_capacity(capacity);
    let mut handle = file.take(limit64 + 1);
    handle.read_to_end(&mut bytes).ok()?;
    if bytes.len() > limit {
        return None;
    }
    Some((stamp, Bytes::from(bytes)))
}

fn read_asset(home: &Path, configured: Option<&Path>, limit: usize) -> Option<AssetData> {
    let path = super::resolve_allowed_path(home, configured?)?;
    let (stamp, bytes) = read_capped(&path, limit)?;
    let (content_type, is_svg) = content_type_for_image(&path, &bytes)?;
    Some(AssetData {
        bytes,
        content_type,
        is_svg,
        stamp,
    })
}

fn read_text(
    home: &Path,
    configured: Option<&Path>,
    limit: usize,
    content_type: &'static str,
) -> Option<AssetData> {
    let path = super::resolve_allowed_path(home, configured?)?;
    let (stamp, bytes) = read_capped(&path, limit)?;
    std::str::from_utf8(&bytes).ok()?;
    Some(AssetData {
        bytes,
        content_type,
        is_svg: false,
        stamp,
    })
}

pub fn read_logo(home: &Path, branding: &BrandingConfig) -> Option<AssetData> {
    read_asset(home, branding.logo_path.as_deref(), MAX_LOGO_BYTES)
}

pub fn read_favicon(home: &Path, branding: &BrandingConfig) -> Option<AssetData> {
    read_asset(home, branding.favicon_path.as_deref(), MAX_FAVICON_BYTES)
}

pub fn read_custom_css(home: &Path, branding: &BrandingConfig) -> Option<AssetData> {
    read_text(
        home,
        branding.custom_css_path.as_deref(),
        MAX_CSS_BYTES,
        "text/css; charset=utf-8",
    )
}

pub fn read_custom_landing(home: &Path, branding: &BrandingConfig) -> Option<AssetData> {
    read_text(
        home,
        branding.custom_landing_path.as_deref(),
        MAX_HTML_BYTES,
        "text/html; charset=utf-8",
    )
}

static STAGE_SERIAL: AtomicU64 = AtomicU64::new(0);

pub fn stage_uploaded_asset(
    home: &Path,
    kind: AssetKind,
    content_type: &str,
    bytes: &[u8],
) -> Result<StagedAsset, String> {
    let limit = match kind {
        AssetKind::Logo => MAX_LOGO_BYTES,
        AssetKind::Favicon => MAX_FAVICON_BYTES,
    };
    if bytes.is_empty() {
        return Err("uploaded file is empty".to_string());
    }
    if bytes.len() > limit {
        return Err(format!("uploaded file exceeds {limit} bytes"));
    }
    let mime = content_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let ext = match (kind, mime.as_str()) {
        (AssetKind::Logo | AssetKind::Favicon, "image/svg+xml") => "svg",
        (AssetKind::Logo | AssetKind::Favicon, "image/png") => "png",
        (AssetKind::Logo, "image/webp") => "webp",
        (AssetKind::Favicon, "image/x-icon" | "image/vnd.microsoft.icon") => "ico",
        _ => {
            return Err(format!("unsupported content type {mime:?}"));
        }
    };
    let dir = branding_dir(home);
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create branding dir: {e}"))?;
    let stem = match kind {
        AssetKind::Logo => "logo",
        AssetKind::Favicon => "favicon",
    };
    let serial = STAGE_SERIAL.fetch_add(1, Ordering::Relaxed);
    let temp_path = dir.join(format!(
        ".{stem}.{ext}.stage-{}-{serial}",
        std::process::id()
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp_path)
        .map_err(|e| format!("cannot stage branding asset: {e}"))?;
    let write_result = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    if let Err(error) = write_result {
        let _ = std::fs::remove_file(&temp_path);
        return Err(format!("cannot save branding asset: {error}"));
    }
    let filename = format!("{stem}.{ext}");
    let final_path = dir.join(&filename);
    let relative = Path::new(STATE_DIR).join("branding").join(&filename);
    Ok(StagedAsset {
        temp_path,
        final_path,
        relative,
        dir,
        stem,
        ext,
    })
}

pub fn remove_uploaded_asset(home: &Path, kind: AssetKind) {
    let dir = branding_dir(home);
    let stem = match kind {
        AssetKind::Logo => "logo",
        AssetKind::Favicon => "favicon",
    };
    for ext in ["svg", "png", "webp", "ico"] {
        let _ = std::fs::remove_file(dir.join(format!("{stem}.{ext}")));
    }
}

pub(super) fn validation_paths(home: &Path, branding: &BrandingConfig) -> BTreeMap<String, String> {
    let mut errors = BTreeMap::new();
    let paths = [
        (
            "branding.custom_landing_path",
            branding.custom_landing_path.as_deref(),
        ),
        (
            "branding.custom_css_path",
            branding.custom_css_path.as_deref(),
        ),
        (
            "branding.error_pages_dir",
            branding.error_pages_dir.as_deref(),
        ),
        ("branding.logo_path", branding.logo_path.as_deref()),
        ("branding.favicon_path", branding.favicon_path.as_deref()),
    ];
    for (key, path) in paths {
        let Some(path) = path else {
            continue;
        };
        if super::resolve_allowed_path(home, path).is_none() {
            errors.insert(
                key.into(),
                "must point inside the platformd branding or custom directory".into(),
            );
        }
    }
    errors
}
