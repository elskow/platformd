use crate::registry::resolve::{host_of, resolve_with, FetchRequest, FetchResponse};
use crate::registry::{cache_get, cache_put, real_fetch};
use crate::runtime::registry_auth::File;
use platform_domain::Image;

use super::contract::ProjectContract;
use super::error::ContractError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinMode {
    Cached,
    Fresh,
}

pub fn pin(raw: &str, auth: &File, mode: PinMode) -> Result<String, String> {
    let raw = raw.trim();
    if let Some(validated) = already_pinned(raw) {
        return validated;
    }
    let basic = host_of(raw).and_then(|host| auth.basic(&host).map(str::to_string));
    pin_with(raw, basic.as_deref(), mode, &real_fetch)
}

pub fn pin_with(
    raw: &str,
    basic: Option<&str>,
    mode: PinMode,
    fetch: &dyn Fn(FetchRequest) -> Result<FetchResponse, String>,
) -> Result<String, String> {
    let raw = raw.trim();
    if let Some(validated) = already_pinned(raw) {
        return validated;
    }
    if raw.is_empty() {
        return Err("enter an image like redis:7".to_string());
    }
    if mode == PinMode::Cached {
        if let Some(pinned) = cache_get(raw, basic) {
            return Ok(pinned);
        }
    }
    let pinned = resolve_with(raw, basic, fetch).map_err(|error| error.to_string())?;
    if mode == PinMode::Cached {
        cache_put(raw, basic, &pinned);
    }
    Ok(pinned)
}

fn already_pinned(raw: &str) -> Option<Result<String, String>> {
    if raw.contains('@') || raw.starts_with(platform_domain::image::LOCAL_PREFIX) {
        return Some(
            Image::new(raw)
                .map(|image| image.as_str().to_string())
                .map_err(|error| error.to_string()),
        );
    }
    None
}

pub fn pin_contract(
    contract: &mut ProjectContract,
    auth: &File,
    mode: PinMode,
) -> Result<(), ContractError> {
    for (component, app) in &mut contract.apps {
        let Some(raw) = app.image.as_deref() else {
            continue;
        };
        let pinned = pin(raw, auth, mode).map_err(|message| ContractError::BadImage {
            component: component.clone(),
            message,
        })?;
        app.image = Some(pinned);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn local_refs_are_preserved_without_registry_lookup() {
        let local = format!("localhost/platformd/prospectus-web:{}", "a".repeat(64));
        let calls = AtomicUsize::new(0);
        let fetch = |_request: FetchRequest| -> Result<FetchResponse, String> {
            calls.fetch_add(1, Ordering::Relaxed);
            Err("registry must not be queried".to_string())
        };
        assert_eq!(
            pin_with(&local, None, PinMode::Fresh, &fetch).expect("fresh local pin"),
            local
        );
        assert_eq!(
            pin_with(&local, None, PinMode::Cached, &fetch).expect("cached local pin"),
            local
        );
        assert_eq!(calls.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn malformed_local_prefix_refs_are_rejected_without_registry_lookup() {
        let fetch = |_request: FetchRequest| -> Result<FetchResponse, String> {
            Err("registry must not be queried".to_string())
        };
        assert!(pin_with(
            "localhost/platformd/Bad:aaaaaaaa",
            None,
            PinMode::Fresh,
            &fetch
        )
        .is_err());
    }
}
