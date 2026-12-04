//! Operator-tunable policy: the numbers that shape behavior, in one place.
//!
//! Configuration is data. The composition root loads this once and injects it;
//! the runtime reads it from `Config::policy` instead of hardcoding limits at
//! call sites. Each value is typed so a timeout cannot be passed where a byte
//! count is expected, and a zero-sized limit is rejected at parse time.

use platform_domain::Limits;
use serde::Deserialize;
use std::num::{NonZeroU64, NonZeroUsize};
use std::time::Duration;

/// The numbers that shape the daemon's behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Policy {
    pub api: ApiPolicy,
    pub auth: AuthPolicy,
    pub refresh: RefreshPolicy,
    pub fleet: Limits,
}

/// The HTTP plane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApiPolicy {
    /// In-flight connections before new ones are shed with a 503.
    #[serde(default = "default_max_connections")]
    pub max_connections: NonZeroUsize,

    /// Bytes of an already-buffered request read before a shed connection is
    /// answered, so the client can read the 503 instead of seeing a reset.
    #[serde(default = "default_drain_bytes")]
    pub shed_drain_bytes: NonZeroUsize,
}

impl Default for ApiPolicy {
    fn default() -> Self {
        ApiPolicy {
            max_connections: default_max_connections(),
            shed_drain_bytes: default_drain_bytes(),
        }
    }
}

/// The password-proof workers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuthPolicy {
    /// Worker threads running Argon2 proofs. Omitted means one per core
    /// (clamped to the same ceiling so a large host cannot multiply Argon2's
    /// 19 MiB per run); a configured value above the ceiling is a parse error.
    #[serde(default, deserialize_with = "deserialize_workers")]
    pub proof_workers: Option<NonZeroUsize>,

    /// Jobs queued per worker before a login waits.
    #[serde(default = "default_proof_queue")]
    pub proof_queue: NonZeroUsize,
}

impl Default for AuthPolicy {
    fn default() -> Self {
        AuthPolicy {
            proof_workers: None,
            proof_queue: default_proof_queue(),
        }
    }
}

impl AuthPolicy {
    /// The worker count the pool should run with. Configuration above the
    /// ceiling is rejected at parse; this clamps programmatic construction so
    /// a manually built policy still cannot multiply Argon2's memory.
    pub fn workers(self) -> usize {
        let configured = self.proof_workers.map_or_else(
            || std::thread::available_parallelism().map_or(1, NonZeroUsize::get),
            NonZeroUsize::get,
        );
        configured.clamp(1, WORKER_CEILING)
    }
}

/// The status-observation cadence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RefreshPolicy {
    /// Minimum spacing between observations while a console is polling.
    #[serde(default = "default_watched")]
    pub watched: Seconds,

    /// Observation heartbeat when nobody is watching, so transitions still
    /// reach the log.
    #[serde(default = "default_idle")]
    pub idle: Seconds,

    /// The shell's polling quantum.
    #[serde(default = "default_quantum")]
    pub quantum: Millis,
}

impl Default for RefreshPolicy {
    fn default() -> Self {
        RefreshPolicy {
            watched: default_watched(),
            idle: default_idle(),
            quantum: default_quantum(),
        }
    }
}

/// A pure refresh decision: the shell supplies activity and elapsed time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refresh {
    Due,
    Skip,
}

/// Whether a console has touched state since the last observation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    Watched,
    Idle,
}

impl RefreshPolicy {
    pub fn due(self, activity: Activity, since_refresh: Duration) -> Refresh {
        if activity == Activity::Watched || since_refresh >= self.idle.get() {
            Refresh::Due
        } else {
            Refresh::Skip
        }
    }
}

/// A duration in whole seconds, non-zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Seconds(NonZeroU64);

impl Seconds {
    /// # Panics
    /// Panics if `raw` is zero. The callers are const defaults; configuration
    /// values go through `Deserialize`, which rejects zero with an error.
    pub const fn from_static(raw: u64) -> Self {
        match NonZeroU64::new(raw) {
            Some(value) => Seconds(value),
            None => panic!("policy durations must be non-zero"),
        }
    }

    pub const fn get(self) -> Duration {
        Duration::from_secs(self.0.get())
    }
}

impl<'de> Deserialize<'de> for Seconds {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = u64::deserialize(deserializer)?;
        NonZeroU64::new(raw).map(Seconds).ok_or_else(|| {
            <D::Error as serde::de::Error>::custom("a policy duration must be at least 1 second")
        })
    }
}

/// A duration in whole milliseconds, non-zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Millis(NonZeroU64);

impl Millis {
    /// # Panics
    /// Panics if `raw` is zero. The callers are const defaults; configuration
    /// values go through `Deserialize`, which rejects zero with an error.
    pub const fn from_static(raw: u64) -> Self {
        match NonZeroU64::new(raw) {
            Some(value) => Millis(value),
            None => panic!("policy durations must be non-zero"),
        }
    }

    pub const fn get(self) -> Duration {
        Duration::from_millis(self.0.get())
    }
}

impl<'de> Deserialize<'de> for Millis {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = u64::deserialize(deserializer)?;
        NonZeroU64::new(raw).map(Millis).ok_or_else(|| {
            <D::Error as serde::de::Error>::custom(
                "a policy duration must be at least 1 millisecond",
            )
        })
    }
}

const fn nonzero(raw: usize) -> NonZeroUsize {
    match NonZeroUsize::new(raw) {
        Some(value) => value,
        None => panic!("policy limits must be non-zero"),
    }
}

fn default_max_connections() -> NonZeroUsize {
    nonzero(64)
}

fn default_drain_bytes() -> NonZeroUsize {
    nonzero(16 * 1024)
}

/// Argon2 holds ~19 MiB per running proof; four workers is the ceiling the
/// memory budget can absorb on a small node.
const WORKER_CEILING: usize = 4;

fn deserialize_workers<'de, D>(deserializer: D) -> Result<Option<NonZeroUsize>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = Option::<NonZeroUsize>::deserialize(deserializer)?;
    match raw {
        Some(value) if value.get() > WORKER_CEILING => Err(<D::Error as serde::de::Error>::custom(
            format!("proof_workers must be at most {WORKER_CEILING}"),
        )),
        other => Ok(other),
    }
}

fn default_proof_queue() -> NonZeroUsize {
    nonzero(8)
}

fn default_watched() -> Seconds {
    Seconds::from_static(5)
}

fn default_idle() -> Seconds {
    Seconds::from_static(60)
}

fn default_quantum() -> Millis {
    Millis::from_static(250)
}
