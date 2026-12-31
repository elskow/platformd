use super::Api;
use crate::runtime::metrics;
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};

const HOST_METRICS_TTL: Duration = Duration::from_secs(1);
const UNMANAGED_TTL: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy)]
pub(super) struct HostMetricsCache {
    at: Instant,
    memory: metrics::Memory,
    load: metrics::Load,
    uptime: metrics::Uptime,
}

#[derive(Debug)]
pub(super) struct UnmanagedCache {
    at: Instant,
    live: Vec<platform_domain::Name>,
    units: Arc<[String]>,
}

impl Api {
    pub(crate) fn refresh_host_metrics(&self) {
        let mut cache = self
            .host_metrics
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *cache = Some(sample_host_metrics());
    }

    pub fn host_metrics(&self) -> (metrics::Memory, metrics::Load, metrics::Uptime) {
        let mut cache = self
            .host_metrics
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(entry) = cache.as_ref() {
            if entry.at.elapsed() < HOST_METRICS_TTL {
                return (entry.memory, entry.load, entry.uptime);
            }
        }
        let entry = sample_host_metrics();
        let values = (entry.memory, entry.load, entry.uptime);
        *cache = Some(entry);
        values
    }

    pub fn unmanaged_units(&self, apps: &[platform_domain::App]) -> Arc<[String]> {
        let mut cache = self
            .unmanaged
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(entry) = cache.as_ref() {
            if entry.at.elapsed() < UNMANAGED_TTL
                && entry.live.len() == apps.len()
                && entry
                    .live
                    .iter()
                    .zip(apps)
                    .all(|(name, app)| name.as_str() == app.name.as_str())
            {
                return Arc::clone(&entry.units);
            }
        }
        let live: Vec<platform_domain::Name> =
            apps.iter().map(|app| app.name.clone()).collect();
        let dirs = self.install_dirs();
        let units: Arc<[String]> = crate::runtime::install::unmanaged_units(&dirs, &live).into();
        *cache = Some(UnmanagedCache {
            at: Instant::now(),
            live,
            units: Arc::clone(&units),
        });
        units
    }

    pub(crate) fn refresh_unmanaged_units(&self) {
        if let Ok(fleet) = self.fleet() {
            let _ = self.unmanaged_units(&fleet.apps);
        }
    }
}

fn sample_host_metrics() -> HostMetricsCache {
    let sample = metrics::read();
    HostMetricsCache {
        at: Instant::now(),
        memory: sample.memory,
        load: sample.load,
        uptime: sample.uptime,
    }
}
