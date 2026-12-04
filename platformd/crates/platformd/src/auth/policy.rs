use serde::Deserialize;
use std::num::NonZeroUsize;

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

const fn nonzero(raw: usize) -> NonZeroUsize {
    match NonZeroUsize::new(raw) {
        Some(value) => value,
        None => panic!("policy limits must be non-zero"),
    }
}

fn default_proof_queue() -> NonZeroUsize {
    nonzero(8)
}
