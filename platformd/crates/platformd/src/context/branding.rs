use super::Api;
use crate::runtime::branding::{
    detected_error_pages, read_custom_css, read_custom_landing, read_favicon, read_logo,
    remove_uploaded_asset, resolve_allowed_path, stage_uploaded_asset, stamp_file,
    validate_branding_paths, write_nginx_branding_file, AssetData, AssetKind, BrandingConfig,
    FileStamp, StagedAsset,
};
use bytes::Bytes;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub struct BrandingAsset {
    pub bytes: Bytes,
    pub content_type: &'static str,
    pub is_svg: bool,
    pub etag: String,
    pub last_modified: String,
}

struct CacheEntry {
    path: PathBuf,
    stamp: FileStamp,
    asset: BrandingAsset,
}

#[derive(Default)]
pub(crate) struct BrandingCache {
    logo: Mutex<Option<CacheEntry>>,
    favicon: Mutex<Option<CacheEntry>>,
    css: Mutex<Option<CacheEntry>>,
    landing: Mutex<Option<CacheEntry>>,
}

fn stamp_etag(stamp: &FileStamp) -> String {
    let (secs, nanos) = stamp
        .modified
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or((0, 0), |d| (d.as_secs(), d.subsec_nanos()));
    format!("\"{:x}-{:x}-{:x}\"", stamp.len, secs, nanos)
}

const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = (if z >= 0 { z } else { z - 146_096 }) / 146_097;
    let doe = (z - era * 146_097).cast_unsigned();
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe.cast_signed() + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = u32::try_from(doy - (153 * mp + 2) / 5 + 1).expect("civil day fits in u32");
    let month = u32::try_from(if mp < 10 { mp + 3 } else { mp - 9 }).expect("month fits in u32");
    (if month <= 2 { year + 1 } else { year }, month, day)
}

fn http_date(modified: Option<SystemTime>) -> String {
    let secs = modified
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
    let days = (secs / 86_400).cast_signed();
    let rem = secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    let weekday = usize::try_from((days + 4).rem_euclid(7)).expect("weekday fits in usize");
    let month_index = usize::try_from(month - 1).expect("month index fits in usize");
    format!(
        "{}, {:02} {} {:04} {:02}:{:02}:{:02} GMT",
        WEEKDAYS[weekday],
        day,
        MONTHS[month_index],
        year,
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

fn cache_entry(data: AssetData) -> CacheEntry {
    CacheEntry {
        path: PathBuf::new(),
        stamp: data.stamp.clone(),
        asset: BrandingAsset {
            bytes: data.bytes,
            content_type: data.content_type,
            is_svg: data.is_svg,
            etag: stamp_etag(&data.stamp),
            last_modified: http_date(data.stamp.modified),
        },
    }
}

fn cached(
    slot: &Mutex<Option<CacheEntry>>,
    home: &Path,
    configured: Option<&Path>,
    load: impl FnOnce() -> Option<AssetData>,
) -> Option<BrandingAsset> {
    let resolved = resolve_allowed_path(home, configured?)?;
    let stamp = stamp_file(&resolved)?;
    if let Ok(guard) = slot.lock() {
        if let Some(entry) = guard.as_ref() {
            if entry.path == resolved
                && entry.stamp.len == stamp.len
                && entry.stamp.modified == stamp.modified
            {
                return Some(entry.asset.clone());
            }
        }
    }
    let data = load()?;
    let mut entry = cache_entry(data);
    entry.path = resolved;
    let asset = entry.asset.clone();
    if let Ok(mut guard) = slot.lock() {
        *guard = Some(entry);
    }
    Some(asset)
}

impl BrandingCache {
    pub(crate) fn invalidate(&self) {
        for slot in [&self.logo, &self.favicon, &self.css, &self.landing] {
            if let Ok(mut guard) = slot.lock() {
                *guard = None;
            }
        }
    }

    fn logo(&self, home: &Path, branding: &BrandingConfig) -> Option<BrandingAsset> {
        cached(&self.logo, home, branding.logo_path.as_deref(), || {
            read_logo(home, branding)
        })
    }

    fn favicon(&self, home: &Path, branding: &BrandingConfig) -> Option<BrandingAsset> {
        cached(
            &self.favicon,
            home,
            branding.favicon_path.as_deref(),
            || read_favicon(home, branding),
        )
    }

    fn custom_css(&self, home: &Path, branding: &BrandingConfig) -> Option<BrandingAsset> {
        cached(&self.css, home, branding.custom_css_path.as_deref(), || {
            read_custom_css(home, branding)
        })
    }

    fn custom_landing(&self, home: &Path, branding: &BrandingConfig) -> Option<BrandingAsset> {
        cached(
            &self.landing,
            home,
            branding.custom_landing_path.as_deref(),
            || read_custom_landing(home, branding),
        )
    }
}

impl Api {
    pub fn branding_logo(&self) -> Option<BrandingAsset> {
        let config = self.config();
        self.branding_cache.logo(&self.home, &config.branding)
    }

    pub fn branding_favicon(&self) -> Option<BrandingAsset> {
        let config = self.config();
        self.branding_cache.favicon(&self.home, &config.branding)
    }

    pub fn branding_custom_css(&self) -> Option<BrandingAsset> {
        let config = self.config();
        self.branding_cache.custom_css(&self.home, &config.branding)
    }

    pub fn branding_custom_landing(&self) -> Option<BrandingAsset> {
        let config = self.config();
        self.branding_cache
            .custom_landing(&self.home, &config.branding)
    }

    pub fn branding_stage_asset(
        &self,
        kind: AssetKind,
        content_type: &str,
        bytes: &[u8],
    ) -> Result<StagedAsset, String> {
        stage_uploaded_asset(&self.home, kind, content_type, bytes)
    }

    pub fn branding_remove_asset(&self, kind: AssetKind) {
        remove_uploaded_asset(&self.home, kind);
    }

    pub fn branding_validate_paths(
        &self,
        branding: &mut BrandingConfig,
    ) -> BTreeMap<String, String> {
        validate_branding_paths(&self.home, branding)
    }

    pub fn branding_write_nginx_file(
        &self,
        config: &crate::runtime::config::Config,
    ) -> Result<(), String> {
        write_nginx_branding_file(&self.home, config)
    }

    pub fn branding_detected_pages(&self) -> Vec<&'static str> {
        detected_error_pages(&self.home, &self.config().branding)
    }
}
