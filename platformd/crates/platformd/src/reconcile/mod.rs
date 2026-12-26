mod commands;
pub mod report;

use crate::runtime::activation::{Activation, Noop, Systemd};
use crate::runtime::config::Config;
use crate::runtime::helper::HelperClient;
use crate::runtime::install::{install_with_links, uninstall, InstallDirs};
use crate::runtime::projects::{merge, Fleet, Projects};
use crate::runtime::snapshot;
use crate::runtime::spec_file::{self, SpecError, SpecFile};
use crate::runtime::workloads::{StateError, StateStore};
use crate::runtime::Dirs;
use crate::runtime::Ports;
use report::Report;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

struct Sources {
    revision: String,
    fleet: Fleet,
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
    projects: Option<Arc<Projects>>,
}

impl Reconcile {
    pub fn new(config: Config, home: impl Into<PathBuf>) -> Self {
        let home = home.into();
        Reconcile {
            dirs: Dirs::new(&home, &config.paths),
            config,
            dry_run: false,
            store: Arc::new(StateStore::new()),
            projects: None,
        }
    }

    pub fn with_projects(
        config: Config,
        home: impl Into<PathBuf>,
        projects: Arc<Projects>,
    ) -> Self {
        let home = home.into();
        Reconcile {
            dirs: Dirs::new(&home, &config.paths),
            config,
            dry_run: false,
            store: Arc::new(StateStore::new()),
            projects: Some(projects),
        }
    }

    pub fn dry_run(config: Config, home: impl Into<PathBuf>) -> Self {
        let home = home.into();
        Reconcile {
            dirs: Dirs::new(&home, &config.paths),
            config,
            dry_run: true,
            store: Arc::new(StateStore::new()),
            projects: None,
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
            let desired = crate::runtime::load_fleet(&sources.fleet, &self.dirs.env_files);
            crate::runtime::registry_auth::ensure_secure(&self.dirs.registry_auth)?;
            Ok::<_, TickError>(desired)
        })?;

        let (ports, new_ports, routes) = trace.step("plan", || {
            let ports = Ports::load(&self.ports_path())?;
            let new_ports = ports.enforce(desired.apps.iter().map(|checked| &checked.app))?;
            let routes = platform_domain::route::build(
                &desired,
                &sources.fleet.routes,
                &self.config.dns.suffix,
            )?;
            Ok::<_, TickError>((ports, new_ports, routes))
        })?;
        let _ = &ports;

        if self.dry_run {
            return self
                .store
                .read(&self.state_path(), |state| {
                    let mut report = Report::from_desired(
                        &desired,
                        Some(sources.revision.clone()),
                        state.transitions(&desired.apps),
                        routes.len(),
                    );
                    report.project_errors.clone_from(&sources.fleet.errors);
                    report.stale_projects = sources
                        .fleet
                        .stale
                        .iter()
                        .map(|stale| stale.project.to_string())
                        .collect();
                    report.generation = state.generation;
                    report
                })
                .map_err(TickError::from);
        }

        trace.step("apply", || {
            let desired_names: BTreeSet<platform_domain::Name> = desired
                .apps
                .iter()
                .map(|checked| checked.app.name.clone())
                .collect();
            let mut live = desired_names.clone();
            if let Some(projects) = self.projects.as_ref() {
                for stale in &sources.fleet.stale {
                    live.extend(projects.names(&stale.project));
                }
            }
            let frozen: BTreeSet<platform_domain::Name> =
                live.difference(&desired_names).cloned().collect();
            let live_names: Vec<platform_domain::Name> = live.iter().cloned().collect();

            self.store.update(&self.state_path(), |state| {
                let prev_state = state.clone();
                state.sync_metadata(&desired.apps);
                let transitions = state
                    .transitions(&desired.apps)
                    .into_iter()
                    .filter(|transition| !frozen.contains(&transition.name))
                    .collect::<Vec<_>>();
                let mut report = Report::from_desired(
                    &desired,
                    Some(sources.revision.clone()),
                    transitions,
                    routes.len(),
                );
                report.project_errors.clone_from(&sources.fleet.errors);
                report.stale_projects = sources
                    .fleet
                    .stale
                    .iter()
                    .map(|stale| stale.project.to_string())
                    .collect();

                Ports::append(&self.ports_path(), &new_ports)?;

                let dirs = InstallDirs::from_config(&self.dirs.home, &self.dirs.env_files);
                let now = crate::unix_now();
                let mut touched = false;
                let node: &dyn Activation = if self.config.manage_systemd {
                    &NODE
                } else {
                    &NOOP
                };

                let transitions = report.transitions.clone();
                let service_ports = crate::runtime::units::service_ports(desired.deployed());
                for transition in &transitions {
                    let checked = desired
                        .apps
                        .iter()
                        .find(|checked| checked.app.name == transition.name);
                    let app = checked.map(|checked| &checked.app);

                    match (transition.to, app) {
                        (Some(_), Some(app)) => {
                            install_with_links(
                                app,
                                &dirs,
                                revision_for(app, &sources.fleet, &sources.revision),
                                &service_ports,
                            )?;
                            report.installed.push(app.name.clone());
                            touched = true;
                        }
                        (None, _) => {
                            let artifacts =
                                crate::runtime::install::artifacts(&dirs, &transition.name);
                            if let Err(e) = node.stop_and_disable(&transition.name) {
                                report
                                    .activation_errors
                                    .push(format!("{}: {e}", transition.name));
                            } else {
                                let removed = uninstall(&transition.name, &dirs)?;
                                state.retired.insert(transition.name.to_string(), artifacts);
                                report.uninstalled.extend(removed);
                                touched = true;
                            }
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
                    let revision = revision_for(app, &sources.fleet, &sources.revision);
                    let drifted = crate::runtime::units::render_with_links(
                        app,
                        revision,
                        &dirs.env_file_dir(),
                        &service_ports,
                    );
                    let dirs_for_app = dirs.paths_for(&app.name);
                    if !crate::runtime::install::is_current(&drifted, &dirs_for_app) {
                        install_with_links(app, &dirs, revision, &service_ports)?;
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
                    let groups = platform_domain::deployment::groups(&deployed);
                    let revisions: BTreeMap<String, String> = groups
                        .iter()
                        .filter_map(|(deployment, members)| {
                            members.first().map(|app| {
                                (
                                    deployment.clone(),
                                    revision_for(app, &sources.fleet, &sources.revision)
                                        .to_string(),
                                )
                            })
                        })
                        .collect();
                    let (errors, swept) = crate::runtime::install::sync_deployments(
                        &dirs,
                        &sources.revision,
                        &revisions,
                        &groups,
                    );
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

                report.backups.extend(crate::runtime::backup::run_due(
                    &desired,
                    &mut *state,
                    &self.dirs.backups,
                    now,
                ));
                report
                    .orphans_swept
                    .extend(crate::runtime::install::sweep_orphaned_lastgood(
                        &dirs,
                        &live_names,
                    ));
                report.unmanaged = crate::runtime::install::unmanaged_units(&dirs, &live_names);

                if report.activation_errors.is_empty() {
                    let cleanup = crate::runtime::retention::cleanup(
                        self.config.retention,
                        &dirs,
                        &self.dirs.backups,
                        &live_names,
                        state,
                        if self.config.manage_systemd {
                            crate::runtime::retention::Runtime::Managed
                        } else {
                            crate::runtime::retention::Runtime::FilesOnly
                        },
                    );
                    report.purged = cleanup.purged;
                    report.retention_errors = cleanup.errors;
                }

                let route_outcome = apply_routes_if_changed(
                    &self.dirs.helper_socket,
                    &routes,
                    state.generation,
                );
                report.route_outcome = Some(route_outcome);

                if *state != prev_state || !self.dirs.snapshot.exists() {
                    crate::runtime::snapshot::write(&self.dirs.snapshot, &state.snapshot())?;
                }
                report.generation = state.generation;
                Ok(report)
            })
        })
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
            projects: Some(Arc::clone(&api.projects)),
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
            project_errors: report.project_errors,
            stale_projects: report.stale_projects,
            routes_applied: report.route_outcome
                == Some(crate::runtime::helper::ApplyOutcome::Applied),
            routes_error: match &report.route_outcome {
                Some(crate::runtime::helper::ApplyOutcome::Applied) | None => None,
                Some(outcome) => Some(format!("{outcome:?}")),
            },
        })
    }

    fn sources(&self) -> Result<Sources, TickError> {
        let yaml = self.spec_file().read()?;
        let revision = spec_file::revision(&yaml);
        let spec = platform_domain::parse_fleet(&yaml)?;
        let fleet = match self.projects.as_ref() {
            Some(projects) if !self.dry_run => {
                projects.poll(crate::unix_now());
                projects.merge(spec, self.config.policy.fleet, self.config.policy.projects)?
            }
            _ => merge::local_only(spec, self.config.policy.fleet, self.config.policy.projects)?,
        };
        Ok(Sources { revision, fleet })
    }

    fn spec_file(&self) -> SpecFile {
        SpecFile::open(&self.config, &self.dirs.home)
    }
}

fn apply_routes_if_changed(
    socket: &std::path::Path,
    routes: &[platform_domain::Route],
    generation: u64,
) -> crate::runtime::helper::ApplyOutcome {
    use std::sync::{LazyLock, Mutex};
    static APPLIED: LazyLock<Mutex<BTreeMap<PathBuf, Vec<platform_domain::Route>>>> =
        LazyLock::new(|| Mutex::new(BTreeMap::new()));
    if let Ok(guard) = APPLIED.lock() {
        if guard.get(socket).is_some_and(|prev| prev == routes) {
            return crate::runtime::helper::ApplyOutcome::Applied;
        }
    }
    let outcome = HelperClient::at(socket.to_path_buf()).send(routes, generation);
    if outcome == crate::runtime::helper::ApplyOutcome::Applied {
        if let Ok(mut guard) = APPLIED.lock() {
            guard.insert(socket.to_path_buf(), routes.to_vec());
        }
    }
    outcome
}

fn revision_for<'a>(app: &platform_domain::App, fleet: &'a Fleet, fallback: &'a str) -> &'a str {
    fleet
        .revisions
        .get(&app.name)
        .map_or(fallback, String::as_str)
}

#[derive(Debug, thiserror::Error)]
pub enum TickError {
    #[error(transparent)]
    Spec(#[from] SpecError),
    #[error(transparent)]
    Merge(#[from] crate::runtime::projects::MergeError),
    #[error(transparent)]
    Parse(#[from] platform_domain::ParseError),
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
