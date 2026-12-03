pub mod commands;
pub mod report;

use crate::runtime::activation::{Activation, Noop, Systemd};
use crate::runtime::config::Config;
use crate::runtime::git::{self, Sources};
use crate::runtime::helper::HelperClient;
use crate::runtime::install::{install, uninstall, InstallDirs};
use crate::runtime::routes::RouteTable;
use crate::runtime::snapshot;
use crate::runtime::workloads::{State, StateError, StateStore};
use crate::runtime::Ports;
use platform_domain::LoadError;
use report::Report;
use std::path::{Path, PathBuf};

const NODE: Systemd = Systemd;
const NOOP: Noop = Noop;

/// Reconcile in the background, detached from the request that triggered it.
pub fn spawn(api: &crate::context::Api) {
    let config = api.config.clone();
    let home = api.home.clone();
    std::thread::spawn(move || {
        let _ = commands::tick_now(&config, &home);
    });
}

#[derive(Debug)]
pub struct Reconcile {
    config: Config,
    home: PathBuf,
    dry_run: bool,
}

impl Reconcile {
    pub fn new(config: Config, home: impl Into<PathBuf>) -> Self {
        Reconcile {
            config,
            home: home.into(),
            dry_run: false,
        }
    }

    pub fn dry_run(config: Config, home: impl Into<PathBuf>) -> Self {
        Reconcile {
            config,
            home: home.into(),
            dry_run: true,
        }
    }

    pub fn home(&self) -> &Path {
        &self.home
    }

    pub fn state_path(&self) -> PathBuf {
        self.home.join(&self.config.paths.state)
    }

    pub fn tick(&self) -> Result<Report, TickError> {
        self.tick_traced().0
    }

    /// One reconcile pass with a phase trace. The trace survives a failure, which
    /// is exactly when the phases matter.
    pub fn tick_traced(&self) -> (Result<Report, TickError>, crate::trace::Trace) {
        let mut trace = crate::trace::Trace::begin("reconcile", crate::unix_now());
        let outcome = self.tick_inner(&mut trace);
        let trace = if outcome.is_ok() {
            trace.finish()
        } else {
            trace.finish_failed()
        };
        (outcome, trace)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one linear reconcile pass: load, install, activate, then report"
    )]
    fn tick_inner(&self, trace: &mut crate::trace::Trace) -> Result<Report, TickError> {
        let sources = trace.step("git", || self.sources())?;
        let desired = trace.step("spec", || {
            let desired = crate::runtime::load_with(
                &sources.yaml,
                &self.home.join(&self.config.paths.env_files),
                self.config.budget_mib,
            )?;
            crate::runtime::registry_auth::ensure_secure(
                &self.home.join(&self.config.paths.registry_auth),
            )?;
            Ok::<_, TickError>(desired)
        })?;

        let (ports, new_ports, routes) = trace.step("plan", || {
            let ports = Ports::load(&self.ports_path())?;
            let new_ports = ports.enforce(desired.apps.iter().map(|checked| &checked.app))?;
            let routes = RouteTable::build(&desired, &self.config.dns.suffix)?;
            Ok::<_, TickError>((ports, new_ports, routes))
        })?;
        let _ = &ports;

        if self.dry_run {
            return StateStore::new()
                .read(&self.state_path(), |state| {
                    let mut report = Report::from_desired(
                        &desired,
                        sources.commit.clone(),
                        state.transitions(&desired.apps),
                        routes.len(),
                    );
                    report.generation = state.generation;
                    report
                })
                .map_err(TickError::from);
        }

        trace.step("apply", || {
            StateStore::new().update(&self.state_path(), |state| {
                state.sync_metadata(&desired.apps);
                let transitions = state.transitions(&desired.apps);
                let mut report = Report::from_desired(
                    &desired,
                    sources.commit.clone(),
                    transitions,
                    routes.len(),
                );

                Ports::append(&self.ports_path(), &new_ports)?;

                let commit = report.commit.clone().unwrap_or_else(|| "local".into());
                let dirs = InstallDirs::under_home(&self.home);
                let now = crate::unix_now();
                let mut touched = false;
                let node: &dyn Activation = if self.config.manage_systemd {
                    &NODE
                } else {
                    &NOOP
                };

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
                            if self.config.manage_systemd {
                                report
                                    .warm_ups
                                    .push(crate::runtime::workloads::warm_up(node, app));
                            }
                        }
                        (None, _) => {
                            if let Err(e) = node.stop_and_disable(&transition.name) {
                                report
                                    .activation_errors
                                    .push(format!("{}: {e}", transition.name));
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
                    let drifted = crate::runtime::units::render(app, &commit);
                    let dirs_for_app = dirs.paths_for(&app.name);
                    if !crate::runtime::install::is_current(&drifted, &dirs_for_app) {
                        install(app, &dirs, &commit)?;
                        report.reinstalled.push(app.name.clone());
                        touched = true;
                    }
                }

                if touched {
                    let installed = report
                        .changed_units()
                        .iter()
                        .map(|name| {
                            (
                                name.clone(),
                                report.kinds.get(name).copied().unwrap_or_default(),
                                report.deployments.get(name).cloned(),
                            )
                        })
                        .collect::<Vec<_>>();
                    report.activation_errors.extend(
                        crate::runtime::workloads::activate(
                            node,
                            &installed,
                            &state.stopped_deployments,
                        )
                        .into_iter()
                        .map(|error| error.to_string()),
                    );
                    let reinstalled = report.reinstalled.clone();
                    for outcome in crate::runtime::workloads::refresh_bridges(node, &reinstalled) {
                        match outcome {
                            crate::runtime::workloads::BridgeRefresh::Restarted(name) => {
                                report
                                    .activation_errors
                                    .push(format!("{name}: bridge restarted for new config"));
                            }
                            crate::runtime::workloads::BridgeRefresh::Failed(error) => {
                                report.activation_errors.push(error.to_string());
                            }
                        }
                    }
                }
                if self.config.manage_systemd {
                    let deployed: Vec<platform_domain::App> = desired.deployed().cloned().collect();
                    let live = platform_domain::deployment::groups(&deployed);
                    let (errors, swept) =
                        crate::runtime::install::sync_deployments(&dirs, &commit, &live);
                    report.activation_errors.extend(errors);
                    report.orphans_swept.extend(swept);
                    let observed = crate::runtime::workloads::observe_deployed(
                        node,
                        &desired,
                        &mut *state,
                        now,
                    );
                    report.transitions.extend(observed);
                    report.activation_errors.extend(
                        crate::runtime::workloads::heal(node, &desired, &state.stopped_deployments)
                            .into_iter()
                            .map(|error| error.to_string()),
                    );
                }

                self.run_backups(&desired, &mut *state, &mut report, now);
                let live_names = desired
                    .apps
                    .iter()
                    .map(|checked| checked.app.name.clone())
                    .collect::<Vec<_>>();
                report
                    .orphans_swept
                    .extend(crate::runtime::install::sweep_orphaned_lastgood(
                        &dirs,
                        &live_names,
                    ));
                report.unmanaged = crate::runtime::install::unmanaged_units(&dirs, &live_names);

                let client = HelperClient::at(&self.config.paths.helper_socket);
                report.route_outcome = Some(client.send(&routes, state.generation));

                crate::runtime::snapshot::write(
                    &self.home.join(&self.config.paths.snapshot),
                    &state.snapshot(),
                )?;
                report.generation = state.generation;
                Ok(report)
            })
        })
    }

    fn run_backups(
        &self,
        desired: &platform_domain::DesiredState,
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
            let outcome = crate::backup::run(plan, &root, now, &crate::adapters::podman::Podman);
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

    fn ports_path(&self) -> PathBuf {
        self.home.join(&self.config.paths.ports_tbl)
    }

    /// A handle for one request: the node's config and home, borrowed from `Api`.
    ///
    /// Request code never names a path or holds the root; it asks for a handle.
    pub fn for_api(api: &crate::context::Api) -> Self {
        Reconcile::new(api.config.clone(), api.home.clone())
    }

    /// Run one reconcile pass now, for a request that changed the desired state.
    pub fn tick_now(&self) -> Result<report::TickSummary, TickError> {
        commands::tick_now(&self.config, &self.home)
    }

    /// Clear a workload's failed state, then reconcile.
    pub fn retry(&self, name: &platform_domain::Name) -> Result<bool, TickError> {
        commands::retry(&self.config, &self.home, name)
    }

    /// Restore the last-good units recorded for a workload.
    pub fn restore_units(&self, name: &platform_domain::Name) -> Result<Vec<PathBuf>, String> {
        commands::restore_units(&self.config, &self.home, name)
    }

    pub fn refresh_status(&self) -> Result<Vec<crate::runtime::workloads::Transition>, TickError> {
        if !self.config.manage_systemd {
            return Ok(Vec::new());
        }
        let (observed, snapshot) = StateStore::new().update(&self.state_path(), |state| {
            let observed =
                crate::runtime::workloads::observe_recorded(&NODE, &mut *state, crate::unix_now());
            Ok::<_, TickError>((observed, state.snapshot()))
        })?;
        if observed.is_empty() {
            return Ok(Vec::new());
        }
        crate::runtime::snapshot::write(&self.home.join(&self.config.paths.snapshot), &snapshot)?;
        Ok(observed)
    }

    pub fn read_desired(&self) -> Result<platform_domain::DesiredState, TickError> {
        let sources = self.sources()?;
        Ok(crate::runtime::load_with(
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

#[derive(Debug, thiserror::Error)]
pub enum TickError {
    #[error(transparent)]
    Git(#[from] git::GitError),
    #[error(transparent)]
    Load(#[from] LoadError),
    #[error(transparent)]
    Ports(#[from] crate::runtime::PortError),
    #[error(transparent)]
    Install(#[from] crate::runtime::install::InstallError),
    #[error(transparent)]
    State(#[from] StateError),
    #[error(transparent)]
    Snapshot(#[from] snapshot::SnapshotError),
    #[error(transparent)]
    Routes(#[from] crate::runtime::routes::RouteError),
    #[error(transparent)]
    RegistryAuth(#[from] crate::runtime::registry_auth::AuthError),
}
