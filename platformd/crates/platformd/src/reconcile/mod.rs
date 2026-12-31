mod commands;
mod construct;
mod maintenance;
pub mod report;

use crate::runtime::activation::{Activation, Noop, Systemd};
use crate::runtime::config::Config;
use crate::runtime::install::{install_fleet_slice, install_with_limits, uninstall, InstallDirs};
use crate::runtime::projects::{Fleet, Projects};
use crate::runtime::spec_file::SpecFile;
use crate::runtime::units::{render_with_limits, ResourceLimits};
use crate::runtime::workloads::{InstalledUnit, SleepMode, StateStore};
use crate::runtime::Dirs;
use crate::runtime::Ports;
pub use commands::spawn;
use maintenance::revision_for;
pub use maintenance::TickError;
use platform_domain::{Lifecycle, Name};
use report::Report;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, RwLock};

pub(super) struct Sources {
    revision: String,
    fleet: Fleet,
}

const NODE: Systemd = Systemd;
const NOOP: Noop = Noop;

#[derive(Debug)]
pub struct Reconcile {
    config: Arc<RwLock<Arc<Config>>>,
    dirs: Dirs,
    dry_run: bool,
    store: Arc<StateStore>,
    projects: Option<Arc<Projects>>,
    applied_publication: Arc<Mutex<Option<crate::runtime::branding::NginxPublication>>>,
    serial: Arc<Mutex<()>>,
    proxy: Option<crate::proxy::Proxy>,
}

impl Reconcile {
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
        let _serial = self
            .serial
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let config = self.current_config();
        let sources = trace.step("git", || self.sources())?;
        let desired = trace.step("spec", || {
            let desired = crate::runtime::load_fleet(&sources.fleet, &self.dirs.env_files);
            crate::runtime::registry_auth::ensure_secure(&self.dirs.registry_auth)?;
            Ok::<_, TickError>(desired)
        })?;
        if self.dry_run {
            let ports = Ports::load(&self.dirs.ports_tbl)?;
            let assigned = ports.preview_assign(desired.apps.iter().map(|c| &c.app))?;
            let (routes, route_warnings) = trace.step("plan", || {
                maintenance::plan_routes(
                    &desired,
                    &sources.fleet,
                    assigned.as_table(),
                    &config.dns.suffix,
                )
                .map_err(TickError::from)
            })?;
            return self
                .store
                .read(self.state_path_ref(), |state| {
                    let mut report = Report::from_desired(
                        &desired,
                        Some(sources.revision.clone()),
                        state.transitions(&desired.apps),
                        routes.len(),
                    );
                    report.project_errors.clone_from(&sources.fleet.errors);
                    report.project_errors.extend(route_warnings);
                    report.stale_projects = sources
                        .fleet
                        .stale
                        .iter()
                        .map(|s| s.project.to_string())
                        .collect();
                    report.generation = state.generation;
                    report
                })
                .map_err(TickError::from);
        }

        trace.step("apply", || {
            let desired_names: BTreeSet<Name> = desired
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
            let frozen: BTreeSet<Name> = live.difference(&desired_names).cloned().collect();
            let live_names: Vec<Name> = live.iter().cloned().collect();

            let dirs = InstallDirs::from_config(&self.dirs.home, &self.dirs.env_files);
            let now = crate::unix_now();
            let limits_policy = if config.policy.fleet.enforce_limits {
                ResourceLimits::Enforced
            } else {
                ResourceLimits::Uncapped
            };
            let sleep_mode = if config.policy.sleep.enabled {
                SleepMode::Enabled
            } else {
                SleepMode::Disabled
            };
            let mut slice_changed = false;
            let mut slice_err = None;
            if config.manage_systemd {
                let slice_budget = config
                    .policy
                    .fleet
                    .enforce_limits
                    .then_some(config.policy.fleet.budget_mib);
                match install_fleet_slice(&dirs, slice_budget, &sources.revision) {
                    Ok((_, changed)) => slice_changed = changed,
                    Err(err) => slice_err = Some(format!("app-fleet.slice: {err}")),
                }
            }

            let update_result = self.store.update(self.state_path_ref(), |state| {
                let prev_state = state.clone();
                let running_before: BTreeSet<Name> = state
                    .workloads
                    .iter()
                    .filter(|(_, w)| matches!(w.lifecycle, Lifecycle::Running | Lifecycle::Frozen))
                    .filter_map(|(k, _)| Name::new(k.clone()).ok())
                    .collect();
                let mut ports = Ports::load(&self.dirs.ports_tbl)?;
                let new_ports = ports.assign(desired.apps.iter().map(|checked| &checked.app))?;
                Ports::append(&self.dirs.ports_tbl, &new_ports)?;
                let (routes, route_warnings) = maintenance::plan_routes(
                    &desired,
                    &sources.fleet,
                    ports.as_table(),
                    &config.dns.suffix,
                )?;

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
                if let Some(err) = slice_err.take() {
                    report.activation_errors.push(err);
                }
                report.project_errors.clone_from(&sources.fleet.errors);
                report.project_errors.extend(route_warnings.iter().cloned());
                report.stale_projects = sources
                    .fleet
                    .stale
                    .iter()
                    .map(|stale| stale.project.to_string())
                    .collect();

                let mut touched = slice_changed;
                let node: &dyn Activation = if config.manage_systemd { &NODE } else { &NOOP };

                let transitions = report.transitions.clone();
                let service_ports = crate::runtime::units::service_ports(desired.deployed());
                let link_ports = crate::runtime::units::link_ports(desired.deployed());
                let mut just_installed = BTreeSet::new();
                for transition in &transitions {
                    let checked = desired
                        .apps
                        .iter()
                        .find(|checked| checked.app.name == transition.name);
                    let app = checked.map(|checked| &checked.app);

                    match (transition.to, app) {
                        (Some(Lifecycle::Unconfigured), _) => {
                            if transition.from.is_some() {
                                if let Err(e) = node.stop_and_disable(&transition.name) {
                                    report
                                        .activation_errors
                                        .push(format!("{}: {e}", transition.name));
                                    continue;
                                }
                                touched = true;
                            }
                        }
                        (Some(_), Some(app)) => {
                            install_with_limits(
                                app,
                                &dirs,
                                revision_for(app, &sources.fleet, &sources.revision),
                                &service_ports,
                                &link_ports,
                                ports.recorded(&app.name),
                                limits_policy,
                            )?;
                            report.installed.push(app.name.clone());
                            just_installed.insert(app.name.clone());
                            touched = true;
                        }
                        (None, _) => {
                            let artifacts =
                                crate::runtime::install::artifacts(&dirs, &transition.name);
                            if let Err(e) = node.stop_and_disable(&transition.name) {
                                report
                                    .activation_errors
                                    .push(format!("{}: {e}", transition.name));
                                continue;
                            }
                            let removed = uninstall(&transition.name, &dirs)?;
                            state.retired.insert(transition.name.to_string(), artifacts);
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
                    if just_installed.contains(&app.name) {
                        continue;
                    }
                    let revision = revision_for(app, &sources.fleet, &sources.revision);
                    let drifted = render_with_limits(
                        app,
                        revision,
                        &dirs.env_file_dir(),
                        &service_ports,
                        &link_ports,
                        ports.recorded(&app.name),
                        limits_policy,
                    );
                    let dirs_for_app = dirs.paths_for(&app.name);
                    let legacy = dirs.legacy_socket_path(&app.name).exists()
                        || dirs.legacy_bridge_path(&app.name).exists();
                    if legacy || !crate::runtime::install::is_current(&drifted, &dirs_for_app) {
                        install_with_limits(
                            app,
                            &dirs,
                            revision,
                            &service_ports,
                            &link_ports,
                            ports.recorded(&app.name),
                            limits_policy,
                        )?;
                        report.reinstalled.push(app.name.clone());
                        touched = true;
                    }
                }

                if config.manage_systemd {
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
                    let (errors, swept, dep_changed) = crate::runtime::install::sync_deployments(
                        &dirs,
                        &sources.revision,
                        &revisions,
                        &groups,
                    );
                    report.activation_errors.extend(errors);
                    report.orphans_swept.extend(swept);
                    touched |= dep_changed;
                }

                if touched {
                    let installed = report
                        .changed_units()
                        .iter()
                        .map(|name| {
                            let always_on = desired
                                .apps
                                .iter()
                                .find(|c| &c.app.name == name)
                                .is_some_and(|c| c.app.always_on);
                            InstalledUnit {
                                name: name.clone(),
                                kind: report.kinds.get(name).copied().unwrap_or_default(),
                                deployment: report.deployments.get(name).cloned(),
                                always_on,
                            }
                        })
                        .collect::<Vec<_>>();
                    if installed.is_empty() {
                        if let Err(error) = node.daemon_reload() {
                            report
                                .activation_errors
                                .push(format!("daemon-reload: {error}"));
                        }
                    }
                    report.activation_errors.extend(
                        crate::runtime::workloads::activate_with_running(
                            node,
                            &installed,
                            &state.stopped_deployments,
                            &running_before,
                            sleep_mode,
                        )
                        .into_iter()
                        .map(|error| error.to_string()),
                    );
                }

                if config.manage_systemd {
                    if let Some(proxy) = &self.proxy {
                        for (name, last_active, busy) in proxy.activity() {
                            if let Some(workload) = state.workloads.get_mut(&name) {
                                workload.last_active = workload.last_active.max(last_active);
                                if busy {
                                    workload.last_active = now;
                                }
                            }
                        }
                    }
                    let observed = crate::runtime::workloads::observe_deployed(
                        node,
                        &desired,
                        &mut *state,
                        now,
                    );
                    report.transitions.extend(observed);
                    if sleep_mode == SleepMode::Enabled {
                        let warmed = crate::runtime::workloads::warm_sleep(
                            node,
                            &desired,
                            &mut *state,
                            now,
                            config.policy.sleep.warm_after_secs.get().as_secs(),
                            self.proxy.as_ref(),
                        );
                        report.transitions.extend(warmed.transitions);
                        report
                            .activation_errors
                            .extend(warmed.errors.into_iter().map(|error| error.to_string()));
                        let sleeping = crate::runtime::workloads::sleep_services(
                            node,
                            &desired,
                            &mut *state,
                            now,
                        );
                        report.transitions.extend(sleeping.transitions);
                        report
                            .activation_errors
                            .extend(sleeping.errors.into_iter().map(|error| error.to_string()));
                        if config.policy.fleet.enforce_limits {
                            let evicted = crate::runtime::workloads::evict_lru_over_budget(
                                node,
                                &desired,
                                &mut *state,
                                config.policy.fleet.budget_mib,
                                now,
                            );
                            report.transitions.extend(evicted.transitions);
                            report
                                .activation_errors
                                .extend(evicted.errors.into_iter().map(|error| error.to_string()));
                        }
                    }
                    report.activation_errors.extend(
                        crate::runtime::workloads::heal(node, &desired, state, sleep_mode)
                            .into_iter()
                            .map(|error| error.to_string()),
                    );
                }

                let had_retired = !state.retired.is_empty();
                let snapshot_changed = !state.snapshot_equal(&prev_state);
                let snapshot_state = state.clone();
                report.generation = state.generation;
                Ok::<_, TickError>((
                    report,
                    touched,
                    had_retired,
                    snapshot_state,
                    snapshot_changed,
                    ports,
                    routes,
                ))
            });
            if let Some(proxy) = &self.proxy {
                proxy.clear_freezing();
            }
            let (
                mut report,
                touched,
                had_retired,
                post_state,
                snapshot_changed,
                assigned_ports,
                routes,
            ) = update_result?;

            if config.manage_systemd {
                crate::runtime::workloads::reclaim_frozen(&NODE, &report.transitions);
                if let Some(proxy) = &self.proxy {
                    proxy.set_routes(crate::proxy::routes_for(&desired, &assigned_ports));
                    proxy.set_apps(sources.fleet.apps.clone());
                }
            }
            report
                .orphans_swept
                .extend(crate::runtime::install::sweep_orphaned_lastgood(
                    &dirs,
                    &live_names,
                ));
            report.unmanaged = crate::runtime::install::unmanaged_units(&dirs, &live_names);

            let should_cleanup = report.activation_errors.is_empty() && (touched || had_retired);
            let pages_key = crate::runtime::branding::pages_key(&config);
            let outcome = maintenance::run_post_apply(
                &maintenance::PostApply {
                    store: &self.store,
                    state_path: self.state_path_ref(),
                    snapshot_path: &self.dirs.snapshot,
                    helper_socket: &self.dirs.helper_socket,
                    backups_dir: &self.dirs.backups,
                    dirs: &dirs,
                    retention: config.retention,
                    manage_systemd: config.manage_systemd,
                    desired: &desired,
                    live_names: &live_names,
                    routes: &routes,
                    pages_key: &pages_key,
                    applied_publication: &self.applied_publication,
                    projects: self.projects.as_deref(),
                    should_cleanup,
                    now,
                },
                &post_state,
                if snapshot_changed {
                    maintenance::StateDelta::Changed
                } else {
                    maintenance::StateDelta::Unchanged
                },
            )?;
            report.backups.extend(outcome.backups);
            report.purged = outcome.purged;
            report.retention_errors = outcome.retention_errors;
            report.route_outcome = Some(outcome.route_outcome);
            if let Some(error) = outcome.snapshot_err {
                return Err(TickError::Snapshot(error));
            }
            Ok(report)
        })
    }

    fn spec_file(&self) -> SpecFile {
        SpecFile::open(&self.current_config(), &self.dirs.home)
    }
}
