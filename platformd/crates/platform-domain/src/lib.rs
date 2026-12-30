pub mod compose;
pub mod deployment;
pub mod image;
pub mod kind;
pub mod lifecycle;
pub mod port;
pub mod project;
pub mod route;
pub mod unit_status;

mod app;
mod host;
mod name;
mod quantity;
pub mod render;
mod spec;
mod validation;

pub use app::{
    assign_deployment, default_health, join_command, removal_blocker, split_command, App, Backup,
    RemovalBlocker, Volume, DEFAULT_CPU, DEFAULT_MEM_MIB, DEFAULT_WEB_PORT, MIN_MEM_MIB,
};
pub use host::{Host, HostError, MAX_LABEL_LEN};
pub use image::{Image, ImageError};
pub use kind::{Health, Kind};
pub use lifecycle::{next_from_readiness, next_from_status, Lifecycle, Transition};
pub use name::{Name, NameError};
pub use port::{Port, PortConflict, PortRangeError, Ports, CONTAINER_OFFSET, SOCKET_RANGE};
pub use project::{
    local_limits, reserve, ComponentOverrides, FleetSpec, ProjectError, ProjectSource, Quota,
    QuotaDefaults, QuotaPoolError, RepoSlug, RouteSource, MAX_PROJECTS,
};
pub use quantity::{Duration, DurationError, Mem, MemError};
pub use render::{remove as remove_app, render, render_fleet, upsert};
pub use route::Route;
pub use spec::{
    parse, parse_fleet, validate_fleet, CheckedApp, DesiredState, LoadError, ParseError, Readiness,
};
pub use unit_status::{has_flapped, UnitStatus, FAILURE_THRESHOLD, FAILURE_WINDOW_SECS};
pub use validation::{
    check as check_app, check_all as check_app_all, validate_with, violation::Violation, Limits,
};
