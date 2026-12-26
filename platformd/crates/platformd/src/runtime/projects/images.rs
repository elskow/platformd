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
    if raw.contains('@') {
        return Image::new(raw)
            .map(|_| raw.to_string())
            .map_err(|error| error.to_string());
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
    if raw.contains('@') {
        return Image::new(raw)
            .map(|_| raw.to_string())
            .map_err(|error| error.to_string());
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

pub fn pin_contract(
    contract: &mut ProjectContract,
    auth: &File,
    mode: PinMode,
) -> Result<(), ContractError> {
    for (component, app) in &mut contract.apps {
        app.image = pin(&app.image, auth, mode).map_err(|message| ContractError::BadImage {
            component: component.clone(),
            message,
        })?;
    }
    Ok(())
}
