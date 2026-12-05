pub mod report;

use crate::runtime::activation::{Activation, Noop, Systemd};
use crate::runtime::config::Config;
use crate::runtime::helper::HelperClient;
use crate::runtime::install::{install, uninstall, InstallDirs};
use crate::runtime::snapshot;
use crate::runtime::spec_file::{self, SpecError, SpecFile};
use crate::runtime::workloads::{State, StateError, StateStore};
use crate::runtime::Dirs;
use crate::runtime::Ports;
use platform_domain::LoadError;
use report::Report;
use std::path::PathBuf;
use std::sync::Arc;

struct Sources {
    yaml: String,
    revision: Option<String>,
}

const NODE: Systemd = Systemd;
const NOOP: Noop = Noop;

pub fn spawn(api: &crate::context::Api) {
    let reconcile = Reconcile::for_api(api);
    std::thread::spawn(move || {
        let _ = reconcile.tick_now();
    });
}

#[derive(Debug)]
pub struct Reconcile {
    config: Config,
    dirs: Dirs,
    dry_run: bool,
    store: Arc<StateStore>,
}

impl Reconcile {
    pub fn new(config: Config, home: impl Into<PathBuf>) -> Self {
        let home = home.into();
        Reconcile {
            dirs: Dirs::new(&home, &config.paths),
            config,
            dry_run: false,
            store: Arc::new(StateStore::new()),
        }
    }

    pub fn dry_run(config: Config, home: impl Into<PathBuf>) -> Self {
        let home = home.into();
        Reconcile {
            dirs: Dirs::new(&home, &config.paths),
            config,
            dry_run: true,
            store: Arc::new(StateStore::new()),
        }
    }

    pub fn state_path(&self) -> PathBuf {
        self.dirs.state.clone()
    }

    pub fn tick(&self) -> Result<Report, TickError> {
        self.tick_traced().0
    }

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
                &self.dirs.env_files,
                self.config.policy.fleet,
            )?;
            crate::runtime::registry_auth::ensure_secure(&self.dirs.registry_auth)?;
            Ok::<_, TickError>(desired)
        })?;

        let (ports, new_ports, routes) = trace.step("plan", || {
            let ports = Ports::load(&self.ports_path())?;
            let new_ports = ports.enforce(desired.apps.iter().map(|checked| &checked.app))?;
            let routes = platform_domain::route::build(&desired, &self.config.dns.suffix)?;
            Ok::<_, TickError>((ports, new_ports, routes))
        })?;
        let _ = &ports;

        if self.dry_run {
            return self
                .store
                .read(&self.state_path(), |state| {
                    let mut report = Report::from_desired(
                        &desired,
                        sources.revision.clone(),
                        state.transitions(&desired.apps),
                        routes.len(),
                    );
                    report.generation = state.generation;
                    report
                })
                .map_err(TickError::from);
        }

        trace.step("apply", || {
            self.store.update(&self.state_path(), |state| {
                state.sync_metadata(&desired.apps);
                let transitions = state.transitions(&desired.apps);
                let mut report = Report::from_desired(
                    &desired,
                    sources.revision.clone(),
                    transitions,
                    routes.len(),
                );

                Ports::append(&self.ports_path(), &new_ports)?;

                let revision = report.revision.clone().unwrap_or_else(|| "local".into());
                let dirs = InstallDirs::from_config(&self.dirs.home, &self.dirs.env_files);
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
                            install(app, &dirs, &revision)?;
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
                    let drifted = crate::runtime::units::render_with_env(
                        app,
                        &revision,
                        &dirs.env_file_dir(),
                    );
                    let dirs_for_app = dirs.paths_for(&app.name);
                    if !crate::runtime::install::is_current(&drifted, &dirs_for_app) {
                        install(app, &dirs, &revision)?;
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
                        crate::runtime::install::sync_deployments(&dirs, &revision, &live);
                    report.activation_errors.extend(errors);
                    report.orphans_swept.extend(swept);
                    let observed = crate::runtime::workloads::observe_deployed(
                        node,
                        &desired,
                        &mut *state,
                        now,
                    );
                    report.transitions.extend(observed);
                    let sleeping =
                        crate::runtime::workloads::sleep_services(node, &desired, &mut *state, now);
                    report.transitions.extend(sleeping.transitions);
                    report
                        .activation_errors
                        .extend(sleeping.errors.into_iter().map(|error| error.to_string()));
                    report.activation_errors.extend(
                        crate::runtime::workloads::heal(node, &desired, state)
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

                let client = HelperClient::at(self.dirs.helper_socket.clone());
                report.route_outcome = Some(client.send(&routes, state.generation));

                crate::runtime::snapshot::write(&self.dirs.snapshot, &state.snapshot())?;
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
        let plans =
            crate::runtime::backup::plans(desired.apps.iter().map(|checked| checked.app.clone()));
        if plans.is_empty() {
            return;
        }
        let root = self.dirs.backups.clone();
        for plan in &plans {
            if !crate::runtime::backup::due(plan, state, now) {
                continue;
            }
            let outcome = crate::runtime::backup::run(plan, &root, now);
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
        self.dirs.ports_tbl.clone()
    }

    pub fn for_api(api: &crate::context::Api) -> Self {
        Reconcile {
            config: api.config.clone(),
            dirs: api.dirs.clone(),
            dry_run: false,
            store: Arc::clone(&api.store),
        }
    }

    pub fn tick_now(&self) -> Result<report::TickSummary, TickError> {
        let report = self.tick()?;
        Ok(report::TickSummary {
            generation: report.generation,
            revision: report.revision,
            apps_seen: report.apps_seen,
            configured: report.configured,
            unconfigured: report
                .unconfigured
                .iter()
                .map(ToString::to_string)
                .collect(),
            routes: report.routes,
            transitioned: report
                .transitions
                .iter()
                .map(|transition| transition.name.to_string())
                .collect(),
            unmanaged: report.unmanaged,
            routes_applied: report.route_outcome
                == Some(crate::runtime::helper::ApplyOutcome::Applied),
            routes_error: match &report.route_outcome {
                Some(crate::runtime::helper::ApplyOutcome::Applied) | None => None,
                Some(outcome) => Some(format!("{outcome:?}")),
            },
        })
    }

    pub fn retry(&self, name: &platform_domain::Name) -> Result<bool, TickError> {
        if self.config.manage_systemd {
            let _ = NODE.reset_failed(name);
        }
        let report = self.tick()?;
        Ok(report.transitions.iter().any(|transition| {
            &transition.name == name
                && transition.from == Some(crate::runtime::workloads::Lifecycle::Failed)
                && transition.to.is_some()
        }))
    }

    pub fn restore_units(&self, name: &platform_domain::Name) -> Result<Vec<PathBuf>, String> {
        let dirs = InstallDirs::under_home(&self.dirs.home);
        if !crate::runtime::install::has_lastgood(&dirs, name) {
            return Err(format!("no last-good units recorded for {name}"));
        }
        let restored =
            crate::runtime::install::restore_lastgood(name, &dirs).map_err(|e| e.to_string())?;
        if restored.is_empty() {
            return Err(format!("last-good directory for {name} is empty"));
        }
        if self.config.manage_systemd {
            let _ = NODE.daemon_reload();
        }
        Ok(restored)
    }

    pub fn refresh_status(&self) -> Result<Vec<crate::runtime::workloads::Transition>, TickError> {
        if !self.config.manage_systemd {
            return Ok(Vec::new());
        }
        let (observed, snapshot) = self.store.update(&self.state_path(), |state| {
            let observed =
                crate::runtime::workloads::observe_recorded(&NODE, &mut *state, crate::unix_now());
            Ok::<_, TickError>((observed, state.snapshot()))
        })?;
        if observed.is_empty() {
            return Ok(Vec::new());
        }
        crate::runtime::snapshot::write(&self.dirs.snapshot, &snapshot)?;
        Ok(observed)
    }

    pub fn read_desired(&self) -> Result<platform_domain::DesiredState, TickError> {
        let sources = self.sources()?;
        Ok(crate::runtime::load_with(
            &sources.yaml,
            &self.dirs.env_files,
            self.config.policy.fleet,
        )?)
    }

    fn sources(&self) -> Result<Sources, TickError> {
        let yaml = self.spec_file().read()?;
        Ok(Sources {
            revision: Some(spec_file::revision(&yaml)),
            yaml,
        })
    }

    fn spec_file(&self) -> SpecFile {
        SpecFile::open(&self.config, &self.dirs.home)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum TickError {
    #[error(transparent)]
    Spec(#[from] SpecError),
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
    Routes(#[from] platform_domain::route::RouteError),
    #[error(transparent)]
    RegistryAuth(#[from] crate::runtime::registry_auth::AuthError),
}
