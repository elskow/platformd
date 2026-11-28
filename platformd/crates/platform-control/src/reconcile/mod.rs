pub mod report;

use platform_core::{LoadError, Name};
use platform_runtime::activation::{Activation, Systemd};
use platform_runtime::config::Config;
use platform_runtime::git::{self, Sources};
use platform_runtime::helper::HelperClient;
use platform_runtime::install::{install, orphans as install_orphans, uninstall, InstallDirs};
use platform_runtime::routes::RouteTable;
use platform_runtime::snapshot;
use platform_runtime::workloads::lock_state;
use platform_runtime::workloads::{State, StateError};
use platform_runtime::{units, Ports};
use report::Report;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The node is the only thing that touches systemd. Routing every call through
/// this handle means the reconciler's decisions can be replayed with a
/// recording fake in tests.
const NODE: Systemd = Systemd;

pub struct Reconcile {
    config: Config,
    home: PathBuf,
    dry_run: bool,
}

impl Reconcile {
    pub fn new(config: Config, home: impl Into<PathBuf>, dry_run: bool) -> Self {
        Reconcile {
            config,
            home: home.into(),
            dry_run,
        }
    }

    pub fn home(&self) -> &Path {
        &self.home
    }

    pub fn state_path(&self) -> PathBuf {
        self.home.join(&self.config.paths.state)
    }

    pub fn tick(&self) -> Result<Report, TickError> {
        let sources = self.sources()?;
        let desired = platform_runtime::load_with(
            &sources.yaml,
            &self.home.join(&self.config.paths.env_files),
            self.config.budget_mib,
        )?;

        let ports = Ports::load(&self.ports_path())?;
        let new_ports = ports.enforce(desired.apps.iter().map(|checked| &checked.app))?;

        let mut state = State::load(&self.state_path())?;
        state.sync_metadata(&desired.apps);
        let transitions = state.transitions(&desired.apps);

        let mut report = Report {
            kinds: desired
                .apps
                .iter()
                .map(|checked| (checked.app.name.clone(), checked.app.kind))
                .collect(),
            deployments: desired
                .apps
                .iter()
                .filter_map(|checked| {
                    checked
                        .app
                        .deployment_name()
                        .map(|group| (checked.app.name.clone(), group.to_string()))
                })
                .collect(),
            commit: sources.commit,
            apps_seen: desired.apps.len(),
            configured: desired.configured_count(),
            unconfigured: desired.unconfigured_names().cloned().collect(),
            transitions,
            ..Report::default()
        };
        let routes = RouteTable::build(&desired, &self.config.dns.suffix)?;
        report.routes = routes.len();

        if self.dry_run {
            report.generation = state.generation;
            return Ok(report);
        }

        let _guard = lock_state();

        Ports::append(&self.ports_path(), &new_ports)?;

        let commit = report.commit.clone().unwrap_or_else(|| "local".into());
        let dirs = InstallDirs::under_home(&self.home);
        let now = unix_now();
        let mut touched = false;

        let transitions = report.transitions.clone();
        for transition in &transitions {
            let checked = desired
                .apps
                .iter()
                .find(|checked| checked.app.name == transition.name);
            let app = checked.map(|checked| &checked.app);

            match (transition.to, app) {
                (Some(_), Some(app)) => {
                    install(app, &dirs, &commit)?;
                    report.installed.push(app.name.clone());
                    touched = true;
                    self.warm_up(app, &mut report);
                }
                (None, _) => {
                    if self.config.manage_systemd {
                        if let Err(e) = NODE.stop_and_disable(&transition.name) {
                            report
                                .activation_errors
                                .push(format!("{}: {e}", transition.name));
                        }
                    }
                    let removed = uninstall(&transition.name, &dirs)?;
                    report.uninstalled.extend(removed);
                    touched = true;
                }
                (Some(_), None) => {}
            }
            state.apply(
                transition,
                app,
                checked.map(|checked| &checked.readiness),
                now,
            );
        }

        for app in desired.deployed() {
            let drifted = units::render(app, &commit);
            let dirs_for_app = dirs.paths_for(&app.name);
            if !units_match(&drifted, &dirs_for_app) {
                install(app, &dirs, &commit)?;
                report.reinstalled.push(app.name.clone());
                touched = true;
            }
        }

        if touched {
            let stopped = state.stopped_deployments.clone();
            self.activate(desired_units(&report).as_slice(), &mut report, &stopped);
            let reinstalled = report.reinstalled.clone();
            self.refresh_running_bridges(&reinstalled, &mut report);
        }
        if self.config.manage_systemd {
            if let Err(e) = platform_runtime::install::install_network(&dirs, &commit) {
                report.activation_errors.push(format!("network unit: {e}"));
            }
            let deployed: Vec<platform_core::App> = desired.deployed().cloned().collect();
            let live = platform_core::deployment::groups(&deployed);
            for (deployment, members) in &live {
                if let Err(e) = platform_runtime::install::install_deployment(
                    &dirs, &commit, deployment, members,
                ) {
                    report
                        .activation_errors
                        .push(format!("deployment {deployment}: {e}"));
                }
            }
            if let Ok(entries) = std::fs::read_dir(&dirs.user_units) {
                for entry in entries.flatten() {
                    let name = entry.file_name();
                    let name = name.to_string_lossy();
                    let Some(deployment) = name
                        .strip_prefix("deployment-")
                        .and_then(|rest| rest.strip_suffix(".target"))
                    else {
                        continue;
                    };
                    if !live.contains_key(deployment) {
                        let _ = platform_runtime::install::remove_deployment(&dirs, deployment);
                        report
                            .orphans_swept
                            .push(format!("deployment-{deployment}.target"));
                    }
                }
            }
            self.observe_failures(&desired, &mut state, &mut report, now);
            report
                .activation_errors
                .extend(platform_runtime::workloads::heal(
                    &NODE,
                    &desired,
                    &state.stopped_deployments,
                    self.config.manage_systemd,
                ));
        }

        self.run_backups(&desired, &mut state, &mut report, now);
        self.sweep_orphans(&desired, &mut report);

        let client = HelperClient::at(&self.config.paths.helper_socket);
        report.route_outcome = Some(client.send(&routes, state.generation));

        state.store(&self.state_path())?;
        platform_runtime::snapshot::write(
            &self.home.join(&self.config.paths.snapshot),
            &state.snapshot(),
        )?;
        report.generation = state.generation;
        Ok(report)
    }

    fn activate(&self, installed: &[Name], report: &mut Report, stopped: &BTreeSet<String>) {
        if installed.is_empty() || !self.config.manage_systemd {
            return;
        }
        if let Err(e) = NODE.daemon_reload() {
            report.activation_errors.push(e.to_string());
            return;
        }
        if let Err(e) = NODE.ensure_network() {
            report.activation_errors.push(format!("network: {e}"));
        }
        for name in installed {
            let kind = report.kinds.get(name).copied().unwrap_or_default();
            let deployment = report.deployments.get(name);
            if deployment.is_some_and(|group| stopped.contains(group)) {
                continue;
            }
            if kind.sleeps() {
                if let Err(e) = NODE.enable_socket(name) {
                    report.activation_errors.push(format!("{name}: {e}"));
                }
            } else if let Err(e) = NODE.start_unit(name) {
                report.activation_errors.push(format!("{name}: {e}"));
            }
        }
    }

    fn sweep_orphans(&self, desired: &platform_core::DesiredState, report: &mut Report) {
        let dirs = InstallDirs::under_home(&self.home);
        let live: Vec<Name> = desired
            .apps
            .iter()
            .map(|checked| checked.app.name.clone())
            .collect();
        for name in install_orphans(&dirs, &live) {
            let removed = platform_runtime::install::remove_lastgood(&name, &dirs);
            if !removed.is_empty() {
                report
                    .orphans_swept
                    .push(format!("{name} ({} files)", removed.len()));
            }
        }
    }

    fn run_backups(
        &self,
        desired: &platform_core::DesiredState,
        state: &mut State,
        report: &mut Report,
        now: u64,
    ) {
        let plans = crate::backup::plans(desired.apps.iter().map(|checked| checked.app.clone()));
        if plans.is_empty() {
            return;
        }
        let root = self.home.join(&self.config.paths.backups);
        for plan in &plans {
            if !crate::backup::due(plan, state, now) {
                continue;
            }
            let outcome = crate::backup::run(plan, &root, now);
            match (&outcome.archive, &outcome.error) {
                (Some(archive), _) => {
                    state.backups.insert(plan.name.clone(), now);
                    report.backups.push(format!(
                        "{}: {} ({} pruned)",
                        plan.name,
                        archive.display(),
                        outcome.pruned
                    ));
                }
                (None, Some(error)) => report.backups.push(format!("{}: {error}", plan.name)),
                (None, None) => {}
            }
        }
    }

    fn refresh_running_bridges(&self, changed: &[Name], report: &mut Report) {
        if changed.is_empty() || !self.config.manage_systemd {
            return;
        }
        for name in changed {
            match NODE.bridge_is_active(name) {
                Ok(true) => {
                    if let Err(e) = NODE.restart_bridge(name) {
                        report.activation_errors.push(format!("{name}: {e}"));
                    } else {
                        report
                            .activation_errors
                            .push(format!("{name}: bridge restarted for new config"));
                    }
                }
                Ok(false) => {}
                Err(e) => report.activation_errors.push(format!("{name}: {e}")),
            }
        }
    }

    fn warm_up(&self, app: &platform_core::App, report: &mut Report) {
        if !self.config.manage_systemd {
            return;
        }
        let budget = app.cold_start_budget.secs_value();
        match NODE.probe_health(app.port.container(), &app.health_path, budget) {
            Ok(elapsed) => {
                report
                    .warm_ups
                    .push(format!("{} ready in {}ms", app.name, elapsed.as_millis()))
            }
            Err(e) => report
                .warm_ups
                .push(format!("{} did not warm up: {e}", app.name)),
        }
    }

    fn observe_failures(
        &self,
        desired: &platform_core::DesiredState,
        state: &mut State,
        report: &mut Report,
        now: u64,
    ) {
        for app in desired.deployed() {
            let Ok(status) = NODE.inspect(&app.name) else {
                continue;
            };
            for transition in state.observe(&app.name, &status, now) {
                if transition.to.is_some() {
                    report.transitions.push(transition);
                }
            }
        }
    }

    fn ports_path(&self) -> PathBuf {
        self.home.join(&self.config.paths.ports_tbl)
    }

    pub fn refresh_status(
        &self,
    ) -> Result<Vec<platform_runtime::workloads::Transition>, TickError> {
        if !self.config.manage_systemd {
            return Ok(Vec::new());
        }
        let _guard = lock_state();
        let mut state = State::load(&self.state_path())?;
        let now = unix_now();
        let names = state
            .workloads
            .keys()
            .filter_map(|name| platform_core::Name::new(name.clone()).ok())
            .collect::<Vec<_>>();
        let mut observed = Vec::new();
        for name in names {
            let Ok(status) = NODE.inspect(&name) else {
                continue;
            };
            for transition in state.observe(&name, &status, now) {
                if transition.to.is_some() {
                    observed.push(transition);
                }
            }
        }
        if observed.is_empty() {
            return Ok(Vec::new());
        }
        state.store(&self.state_path())?;
        platform_runtime::snapshot::write(
            &self.home.join(&self.config.paths.snapshot),
            &state.snapshot(),
        )?;
        Ok(observed)
    }

    pub fn read_desired(&self) -> Result<platform_core::DesiredState, TickError> {
        let sources = self.sources()?;
        Ok(platform_runtime::load_with(
            &sources.yaml,
            &self.home.join(&self.config.paths.env_files),
            self.config.budget_mib,
        )?)
    }

    fn sources(&self) -> Result<Sources, TickError> {
        if self.config.git.repo_url.is_empty() {
            return Ok(git::local_source(
                &self.home,
                &self.config.git.apps_yaml_path,
            )?);
        }
        Ok(git::sync(&self.config.git, &git::checkout_dir(&self.home))?)
    }
}

fn units_match(rendered: &units::Units, paths: &platform_runtime::install::UnitPaths) -> bool {
    if let Some(socket) = &rendered.socket {
        if !std::fs::read_to_string(&paths.socket).is_ok_and(|have| &have == socket) {
            return false;
        }
    }
    if let Some(bridge) = &rendered.bridge {
        if !std::fs::read_to_string(&paths.bridge).is_ok_and(|have| &have == bridge) {
            return false;
        }
    }
    std::fs::read_to_string(&paths.container).is_ok_and(|have| have == rendered.container)
}

fn desired_units(report: &Report) -> Vec<Name> {
    report
        .installed
        .iter()
        .chain(report.reinstalled.iter())
        .cloned()
        .collect()
}

pub fn retry(config: &Config, home: &Path, name: &Name) -> Result<bool, TickError> {
    let _ = NODE.reset_failed(name);
    let report = Reconcile::new(config.clone(), home.to_path_buf(), false).tick()?;
    Ok(report
        .transitions
        .iter()
        .any(|transition| &transition.name == name && transition.to.is_some()))
}

pub fn restore_units(
    config: &Config,
    home: &Path,
    name: &Name,
) -> Result<Vec<std::path::PathBuf>, String> {
    let dirs = InstallDirs::under_home(home);
    if !dirs.lastgood_dir(name).is_dir() {
        return Err(format!("no last-good units recorded for {name}"));
    }
    let restored =
        platform_runtime::install::restore_lastgood(name, &dirs).map_err(|e| e.to_string())?;
    if restored.is_empty() {
        return Err(format!("last-good directory for {name} is empty"));
    }
    if config.manage_systemd {
        let _ = NODE.daemon_reload();
    }
    Ok(restored)
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Debug, thiserror::Error)]
pub enum TickError {
    #[error(transparent)]
    Git(#[from] git::GitError),
    #[error(transparent)]
    Load(#[from] LoadError),
    #[error(transparent)]
    Ports(#[from] platform_runtime::PortError),
    #[error(transparent)]
    Install(#[from] platform_runtime::install::InstallError),
    #[error(transparent)]
    State(#[from] StateError),
    #[error(transparent)]
    Snapshot(#[from] snapshot::SnapshotError),
    #[error(transparent)]
    Routes(#[from] platform_runtime::routes::RouteError),
}
