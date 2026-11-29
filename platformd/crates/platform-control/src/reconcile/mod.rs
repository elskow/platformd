pub mod commands;
pub mod report;

use platform_core::LoadError;
use platform_runtime::activation::{Activation, Noop, Systemd};
use platform_runtime::config::Config;
use platform_runtime::git::{self, Sources};
use platform_runtime::helper::HelperClient;
use platform_runtime::install::{install, uninstall, InstallDirs};
use platform_runtime::routes::RouteTable;
use platform_runtime::snapshot;
use platform_runtime::workloads::{State, StateError, StateStore};
use platform_runtime::Ports;
use report::Report;
use std::path::{Path, PathBuf};

const NODE: Systemd = Systemd;
const NOOP: Noop = Noop;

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
        let sources = self.sources()?;
        let desired = platform_runtime::load_with(
            &sources.yaml,
            &self.home.join(&self.config.paths.env_files),
            self.config.budget_mib,
        )?;

        platform_runtime::registry_auth::ensure_secure(
            &self.home.join(&self.config.paths.registry_auth),
        )?;

        let ports = Ports::load(&self.ports_path())?;
        let new_ports = ports.enforce(desired.apps.iter().map(|checked| &checked.app))?;
        let routes = RouteTable::build(&desired, &self.config.dns.suffix)?;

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

        StateStore::new().update(&self.state_path(), |state| {
            state.sync_metadata(&desired.apps);
            let transitions = state.transitions(&desired.apps);
            let mut report =
                Report::from_desired(&desired, sources.commit.clone(), transitions, routes.len());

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
                                .push(platform_runtime::workloads::warm_up(node, app));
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
                let drifted = platform_runtime::units::render(app, &commit);
                let dirs_for_app = dirs.paths_for(&app.name);
                if !platform_runtime::install::is_current(&drifted, &dirs_for_app) {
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
                    platform_runtime::workloads::activate(
                        node,
                        &installed,
                        &state.stopped_deployments,
                    )
                    .into_iter()
                    .map(|error| error.to_string()),
                );
                let reinstalled = report.reinstalled.clone();
                for outcome in platform_runtime::workloads::refresh_bridges(node, &reinstalled) {
                    match outcome {
                        platform_runtime::workloads::BridgeRefresh::Restarted(name) => {
                            report
                                .activation_errors
                                .push(format!("{name}: bridge restarted for new config"));
                        }
                        platform_runtime::workloads::BridgeRefresh::Failed(error) => {
                            report.activation_errors.push(error.to_string());
                        }
                    }
                }
            }
            if self.config.manage_systemd {
                let deployed: Vec<platform_core::App> = desired.deployed().cloned().collect();
                let live = platform_core::deployment::groups(&deployed);
                let (errors, swept) =
                    platform_runtime::install::sync_deployments(&dirs, &commit, &live);
                report.activation_errors.extend(errors);
                report.orphans_swept.extend(swept);
                let observed =
                    platform_runtime::workloads::observe_deployed(node, &desired, &mut *state, now);
                report.transitions.extend(observed);
                report.activation_errors.extend(
                    platform_runtime::workloads::heal(node, &desired, &state.stopped_deployments)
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
                .extend(platform_runtime::install::sweep_orphaned_lastgood(
                    &dirs,
                    &live_names,
                ));
            report.unmanaged = platform_runtime::install::unmanaged_units(&dirs, &live_names);

            let client = HelperClient::at(&self.config.paths.helper_socket);
            report.route_outcome = Some(client.send(&routes, state.generation));

            platform_runtime::snapshot::write(
                &self.home.join(&self.config.paths.snapshot),
                &state.snapshot(),
            )?;
            report.generation = state.generation;
            Ok(report)
        })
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

    fn ports_path(&self) -> PathBuf {
        self.home.join(&self.config.paths.ports_tbl)
    }

    pub fn refresh_status(
        &self,
    ) -> Result<Vec<platform_runtime::workloads::Transition>, TickError> {
        if !self.config.manage_systemd {
            return Ok(Vec::new());
        }
        let (observed, snapshot) = StateStore::new().update(&self.state_path(), |state| {
            let observed = platform_runtime::workloads::observe_recorded(
                &NODE,
                &mut *state,
                crate::unix_now(),
            );
            Ok::<_, TickError>((observed, state.snapshot()))
        })?;
        if observed.is_empty() {
            return Ok(Vec::new());
        }
        platform_runtime::snapshot::write(&self.home.join(&self.config.paths.snapshot), &snapshot)?;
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
    #[error(transparent)]
    RegistryAuth(#[from] platform_runtime::registry_auth::AuthError),
}
