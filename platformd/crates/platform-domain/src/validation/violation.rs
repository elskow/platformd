use crate::app::App;

// Deployment limits are configuration (`Limits`); the constants below are
// safety bounds and accounting invariants that an operator must not widen.
pub(crate) const BUDGET_LIMIT_MIB: u32 = 1536;
pub(crate) const MAX_APPS: usize = 24;
pub(crate) const MAX_SPEC_BYTES: usize = 64 * 1024;
pub(crate) const IDLE_TIMEOUT_SECS: std::ops::RangeInclusive<u64> = 60..=86_400;
pub(crate) const COLD_START_SECS: std::ops::RangeInclusive<u64> = 5..=50;
pub(crate) const MAX_HEALTH_PATH_BYTES: usize = 128;
pub(crate) const MAX_CPU: f32 = 4.0;
pub(crate) const MIN_CPU: f32 = 0.01;
pub(crate) const SECRET_KEY_HINTS: [&str; 4] = ["token", "secret", "key", "pass"];

pub(crate) fn has_control_chars(value: &str) -> bool {
    value.bytes().any(|byte| byte <= 0x20 || byte == 0x7f)
}
#[derive(Debug, PartialEq, thiserror::Error)]
pub enum Violation {
    #[error("spec exceeds {MAX_SPEC_BYTES} bytes (V13)")]
    SpecTooLarge,
    #[error("more than {limit} components (V13)")]
    TooManyApps { limit: usize },
    #[error("duplicate name {0} (V1)")]
    DuplicateName(String),
    #[error("duplicate port {0} (V3)")]
    DuplicatePort(u16),
    #[error("{name}: mem {mib} MiB below the {profile} floor {floor} MiB (V6)")]
    MemBelowFloor {
        name: String,
        mib: u32,
        profile: &'static str,
        floor: u32,
    },
    #[error("{name}: cpu {cpu} must be >= {MIN_CPU} and <= {MAX_CPU} (V8)")]
    CpuOutOfRange { name: String, cpu: f32 },
    #[error("{name}: idle_timeout {secs}s outside {min}s-{max}s (V8)")]
    IdleTimeoutOutOfRange {
        name: String,
        secs: u64,
        min: u64,
        max: u64,
    },
    #[error("{name}: cold_start_budget {secs}s outside {min}s-{max}s (V8)")]
    ColdStartOutOfRange {
        name: String,
        secs: u64,
        min: u64,
        max: u64,
    },
    #[error("{name}: health_path must start with / and be <= {MAX_HEALTH_PATH_BYTES} bytes (V9)")]
    BadHealthPath { name: String },
    #[error("{name}: target_port must be 1-65535 (V15)")]
    BadTargetPort { name: String },
    #[error("{name}: command contains control characters (V11)")]
    BadCommand { name: String },
    #[error("{name}: env key {key:?} is invalid (V10)")]
    InvalidEnvKey { name: String, key: String },
    #[error("{name}: env value for {key:?} contains control characters (V10)")]
    BadEnvValue { name: String, key: String },
    #[error("{name}: env key {key:?} looks like a secret, use env_file (V10)")]
    SecretInEnv { name: String, key: String },
    #[error("{name}: volumes must be named (V11)")]
    UnnamedVolume { name: String },
    #[error("{name}: volume name {value:?} must match [a-z0-9][a-z0-9_-]{{0,62}} (V11)")]
    InvalidVolumeName { name: String, value: String },
    #[error("{name}: volume path {path} must be absolute (V11)")]
    RelativeVolumePath { name: String, path: String },
    #[error("{name}: volume path {path} is invalid (V11)")]
    BadVolumePath { name: String, path: String },
    #[error("{name}: duplicate volume mount path {path} (V11)")]
    DuplicateVolumePath { name: String, path: String },
    #[error("{name}: volume path {path} must not be under /run (V11)")]
    ReservedVolumePath { name: String, path: String },
    #[error("{name}: volume {what} {value:?} contains control characters (V11)")]
    BadVolumeChars {
        name: String,
        what: &'static str,
        value: String,
    },
    #[error("{name}: backup.hour must be 0-23 (V14)")]
    BackupHourOutOfRange { name: String },
    #[error("{name}: backup.keep must be >= 1 (V14)")]
    BackupKeepOutOfRange { name: String },
    #[error("memory budget {used} MiB exceeds {limit} MiB (V7)")]
    BudgetExceeded { used: u32, limit: u32 },
    #[error("{name}: port {port} does not suit a {kind} component ({hint}) (V15)")]
    PortKindMismatch {
        name: String,
        kind: &'static str,
        port: u16,
        hint: &'static str,
    },
    #[error("{name}: a {kind} component cannot use {health} health checks (V15)")]
    HealthKindMismatch {
        name: String,
        kind: &'static str,
        health: &'static str,
    },
    #[error("{name} links to {target}, which is not declared (V16)")]
    UnresolvedLink { name: String, target: String },
    #[error("{name} links to itself (V16)")]
    SelfLink { name: String },
    #[error("{path} is a link cycle (V18)")]
    LinkCycle { path: String },
    #[error("{name} links to {target}, which is outside its deployment {deployment} (V17)")]
    CrossDeploymentLink {
        name: String,
        target: String,
        deployment: String,
    },
}

impl Violation {
    pub fn mem_below_floor(app: &App) -> Self {
        Violation::MemBelowFloor {
            name: app.name.to_string(),
            mib: app.mem.mib_value(),
            profile: app.profile.label(),
            floor: app.profile.mem_floor_mib(),
        }
    }
}
