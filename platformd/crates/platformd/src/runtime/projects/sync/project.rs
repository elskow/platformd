use crate::runtime::registry_auth;
use platform_domain::{parse_fleet, render, validate_with, App, Limits, Name, ProjectSource};
use std::collections::BTreeMap;
use std::num::NonZeroUsize;

use super::super::build::{BuildKey, BuildState};
use super::super::cache::{CachedProject, ProjectStatus};
use super::super::contract::ProjectContract;
use super::super::convert::{convert, preview, PreviewApp};
use super::super::github::Github;
use super::super::images::{pin_contract, PinMode};
use super::super::nix_build::BuiltArchive;
use super::{ProjectChange, Projects};

pub(super) const NOT_CONFIGURED: &str = "the GitHub App is not configured";
pub(super) const NO_INSTALLATION: &str = "the GitHub App installation is not selected";

impl Projects {
    pub(super) fn sync_inner(&self, name: &str, now: u64) -> Result<(), String> {
        let raw = self.spec.read().map_err(|error| error.to_string())?;
        let fleet = parse_fleet(&raw).map_err(|error| error.to_string())?;
        let Some(source) = fleet
            .projects
            .into_iter()
            .find(|project| project.name.as_str() == name)
        else {
            if let Ok(parsed) = Name::new(name) {
                self.remove(&parsed)?;
            }
            return Ok(());
        };
        let settings =
            Github::load(&self.github_path)?.ok_or_else(|| NOT_CONFIGURED.to_string())?;
        let installation = settings
            .installation_id
            .ok_or_else(|| NO_INSTALLATION.to_string())?;
        let token = self
            .github
            .token(&settings, installation)
            .map_err(|error| error.to_string())?;
        let commit = self
            .github
            .resolve_branch(
                &settings,
                installation,
                source.repo.as_str(),
                &source.branch,
            )
            .map_err(|error| error.to_string())?;
        if let Some(old) = self.cache.read_shared(&source.name)? {
            if old.commit == commit && self.try_reuse(&source, old.as_ref(), now)? {
                return Ok(());
            }
        }
        self.refresh(&source, &token, &commit, now)
    }

    /// Returns `Ok(true)` when the cached commit was reused, `Ok(false)` when a full refresh is needed.
    fn try_reuse(
        &self,
        source: &ProjectSource,
        old: &CachedProject,
        now: u64,
    ) -> Result<bool, String> {
        let raw: ProjectContract = serde_json::from_value(old.contract.clone())
            .map_err(|error| format!("{}: cached contract: {error}", source.name))?;
        let Ok(resolved) = old.contract() else {
            return Ok(false);
        };
        let rt = self.runtime();
        let has_builds = raw.has_builds();
        for (component, app) in &raw.apps {
            if app.build.is_some() {
                let Some(local_ref) = resolved
                    .apps
                    .get(component)
                    .and_then(|a| a.image.as_deref())
                else {
                    return Ok(false);
                };
                if !rt.builder.image_exists(local_ref) {
                    return Ok(false);
                }
            }
        }
        let remote_digest_only = raw.apps.values().all(|app| match &app.image {
            Some(img) => img.contains('@'),
            None => true,
        });
        if remote_digest_only {
            let (_, apps_yaml) = self.build_apps(source, &resolved)?;
            if apps_yaml != old.apps_yaml {
                let publish = self.lock_publish();
                let cached = CachedProject {
                    contract: old.contract.clone(),
                    pinned_images: old.pinned_images.clone(),
                    apps_yaml,
                    commit: old.commit.clone(),
                    nar_hash: old.nar_hash.clone(),
                    evaluated_at: old.evaluated_at,
                };
                self.cache.write(&source.name, &cached)?;
                self.write_success(&source.name, now, &old.commit, Some(old.evaluated_at))?;
                if has_builds {
                    self.builds.mark_reused(
                        &BuildKey::Project(source.name.clone()),
                        &old.commit,
                        now,
                    );
                }
                drop(publish);
                self.changed(ProjectChange::FleetChanged);
                return Ok(true);
            }
            self.write_success(&source.name, now, &old.commit, Some(old.evaluated_at))?;
            if has_builds {
                self.builds
                    .mark_reused(&BuildKey::Project(source.name.clone()), &old.commit, now);
            }
            self.changed(ProjectChange::UiOnly);
            return Ok(true);
        }
        let auth = registry_auth::load(&self.registry_auth).map_err(|error| error.to_string())?;
        let mut contract = resolved;
        if pin_contract(&mut contract, &auth, PinMode::Fresh).is_err() {
            return Ok(false);
        }
        let (_, apps_yaml) = self.build_apps(source, &contract)?;
        let pinned = pinned_images(&contract)?;
        let publish = self.lock_publish();
        let cached = CachedProject {
            contract: old.contract.clone(),
            pinned_images: pinned,
            apps_yaml,
            commit: old.commit.clone(),
            nar_hash: old.nar_hash.clone(),
            evaluated_at: now,
        };
        self.cache.write(&source.name, &cached)?;
        self.write_success(&source.name, now, &cached.commit, Some(now))?;
        if has_builds {
            self.builds
                .mark_reused(&BuildKey::Project(source.name.clone()), &old.commit, now);
        }
        drop(publish);
        self.changed(ProjectChange::FleetChanged);
        Ok(true)
    }

    fn refresh(
        &self,
        source: &ProjectSource,
        token: &str,
        commit: &str,
        now: u64,
    ) -> Result<(), String> {
        let rt = self.runtime();
        let auth = registry_auth::load(&self.registry_auth).map_err(|error| error.to_string())?;
        let resolved = rt
            .nix
            .resolve(&source.repo, &source.path, commit, Some(token))
            .map_err(|error| error.to_string())?;
        let raw_contract = resolved.contract.clone();
        let has_builds = raw_contract.has_builds();
        let key = BuildKey::Project(source.name.clone());

        let started = if has_builds {
            let pair = self.builds.start(&key, Some(&resolved.commit), now)?;
            self.changed(ProjectChange::UiOnly);
            Some(pair)
        } else {
            self.builds.remove(&key);
            None
        };

        let result = self.run_refresh(
            source,
            token,
            &resolved,
            &raw_contract,
            &auth,
            started.as_ref(),
            now,
        );
        match result {
            Ok(built_archives) => {
                if let Some((build_id, sink)) = &started {
                    for (component, archive_path) in built_archives {
                        rt.builder
                            .prune_store_archive(&archive_path, &component, sink);
                    }
                    sink.line("build succeeded");
                    let finished = crate::unix_now();
                    let _ =
                        self.builds
                            .finish(&key, build_id, BuildState::Succeeded, None, finished);
                }
                self.changed(ProjectChange::FleetChanged);
                Ok(())
            }
            Err(message) => {
                if let Some((build_id, sink)) = &started {
                    sink.line(&message);
                    sink.line("build failed");
                    let finished = crate::unix_now();
                    let _ = self.builds.finish(
                        &key,
                        build_id,
                        BuildState::Failed,
                        Some(&message),
                        finished,
                    );
                }
                Err(message)
            }
        }
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "refresh coordinates auth, resolved contract, optional build sink, and timestamp"
    )]
    fn run_refresh(
        &self,
        source: &ProjectSource,
        token: &str,
        resolved: &super::super::nix::ResolvedContract,
        raw_contract: &ProjectContract,
        auth: &registry_auth::File,
        started: Option<&(String, super::super::build::LogSink)>,
        now: u64,
    ) -> Result<Vec<(String, std::path::PathBuf)>, String> {
        let mut contract = raw_contract.clone();
        pin_contract(&mut contract, auth, PinMode::Fresh).map_err(|error| error.to_string())?;

        let rt = self.runtime();
        let mut built: Vec<(String, BuiltArchive)> = Vec::new();
        if let Some((build_id, sink)) = started {
            for (component, output) in raw_contract.build_outputs() {
                let out_link = self
                    .builds
                    .gcroots_dir()
                    .join(format!("{build_id}-{component}"));
                let archive = rt
                    .builder
                    .build_archive(
                        source,
                        component,
                        output,
                        &resolved.commit,
                        Some(token),
                        &out_link,
                        sink,
                    )
                    .map_err(|failure| format!("{component}: {}", failure.message))?;
                built.push((component.to_string(), archive));
            }
        }

        let publish = self.lock_publish();
        let mut archive_paths = Vec::with_capacity(built.len());
        if let Some((_, sink)) = started {
            for (component, archive) in &built {
                let target = rt
                    .builder
                    .import_archive(archive.path(), &source.name, component, sink)
                    .map_err(|failure| format!("{component}: {}", failure.message))?;
                let app = contract
                    .apps
                    .get_mut(component)
                    .ok_or_else(|| format!("missing component {component}"))?;
                app.image = Some(target);
                app.build = None;
                archive_paths.push((component.clone(), archive.path().to_path_buf()));
            }
        }
        let (_, apps_yaml) = self.build_apps(source, &contract)?;
        let pinned = pinned_images(&contract)?;
        let raw_json = serde_json::to_value(raw_contract).map_err(|error| error.to_string())?;
        let cached = CachedProject {
            contract: raw_json,
            pinned_images: pinned,
            apps_yaml,
            commit: resolved.commit.clone(),
            nar_hash: resolved.nar_hash.clone(),
            evaluated_at: now,
        };
        self.cache.write(&source.name, &cached)?;
        self.write_success(&source.name, now, &resolved.commit, Some(now))?;
        drop(publish);
        drop(built);
        Ok(archive_paths)
    }

    pub(super) fn evaluate_inner(&self, source: &ProjectSource) -> Result<Vec<PreviewApp>, String> {
        let settings =
            Github::load(&self.github_path)?.ok_or_else(|| NOT_CONFIGURED.to_string())?;
        let installation = settings
            .installation_id
            .ok_or_else(|| NO_INSTALLATION.to_string())?;
        let token = self
            .github
            .token(&settings, installation)
            .map_err(|error| error.to_string())?;
        let commit = self
            .github
            .resolve_branch(
                &settings,
                installation,
                source.repo.as_str(),
                &source.branch,
            )
            .map_err(|error| error.to_string())?;
        let rt = self.runtime();
        let resolved = rt
            .nix
            .resolve(&source.repo, &source.path, &commit, Some(&token))
            .map_err(|error| error.to_string())?;
        let auth = registry_auth::load(&self.registry_auth).map_err(|error| error.to_string())?;
        let mut contract = resolved.contract;
        pin_contract(&mut contract, &auth, PinMode::Cached).map_err(|error| error.to_string())?;
        let apps = preview(source, &contract).map_err(|error| error.to_string())?;
        let quota = source.quota(rt.defaults);
        if contract.apps.len() > quota.apps {
            return Err(format!(
                "{}: declares more than {} components",
                source.name, quota.apps
            ));
        }
        let total_mib: u32 = apps.iter().map(|app| app.mem.mib_value()).sum();
        if total_mib > quota.mib {
            return Err(format!(
                "{}: memory budget {} MiB exceeds quota {} MiB",
                source.name, total_mib, quota.mib
            ));
        }
        Ok(apps)
    }

    pub(super) fn reapply_overrides_inner(&self, name: &Name) -> Result<(), String> {
        let raw = self.spec.read().map_err(|error| error.to_string())?;
        let fleet = parse_fleet(&raw).map_err(|error| error.to_string())?;
        let Some(source) = fleet
            .projects
            .into_iter()
            .find(|project| project.name == *name)
        else {
            return Err(format!("no project named {name}"));
        };
        let Some(old) = self.cache.read(&source.name)? else {
            return Ok(());
        };
        let contract = old.contract()?;
        let (_, apps_yaml) = self.build_apps(&source, &contract)?;
        if apps_yaml == old.apps_yaml {
            return Ok(());
        }
        let publish = self.lock_publish();
        let cached = CachedProject {
            contract: old.contract,
            pinned_images: old.pinned_images,
            apps_yaml,
            commit: old.commit,
            nar_hash: old.nar_hash,
            evaluated_at: old.evaluated_at,
        };
        self.cache.write(&source.name, &cached)?;
        drop(publish);
        self.changed(ProjectChange::FleetChanged);
        Ok(())
    }

    pub(super) fn build_apps(
        &self,
        source: &ProjectSource,
        contract: &ProjectContract,
    ) -> Result<(Vec<App>, String), String> {
        let apps = convert(source, contract).map_err(|error| error.to_string())?;
        let rt = self.runtime();
        let quota = source.quota(rt.defaults);
        let max_apps = NonZeroUsize::new(quota.apps)
            .ok_or_else(|| format!("{}: quota_apps must be at least 1", source.name))?;
        let apps = validate_with(
            apps,
            Limits {
                max_apps,
                budget_mib: quota.mib,
                enforce_limits: rt.enforce_limits,
            },
        )
        .map_err(|error| error.to_string())?;
        let yaml = render(&apps);
        Ok((apps, yaml))
    }

    pub(super) fn write_success(
        &self,
        name: &Name,
        now: u64,
        commit: &str,
        evaluated_at: Option<u64>,
    ) -> Result<(), String> {
        self.cache.write_status(
            name,
            &ProjectStatus {
                last_attempt: now,
                last_error: None,
                commit: Some(commit.to_string()),
                evaluated_at,
            },
        )
    }

    pub(super) fn record_error(&self, name: &str, now: u64, message: &str) {
        let Ok(parsed) = Name::new(name) else {
            return;
        };
        let previous = self.cache.status(&parsed);
        let status = ProjectStatus {
            last_attempt: now,
            last_error: Some(message.to_string()),
            commit: previous.commit,
            evaluated_at: previous.evaluated_at,
        };
        let _ = self.cache.write_status(&parsed, &status);
    }
}

pub(super) fn pinned_images(
    contract: &ProjectContract,
) -> Result<BTreeMap<String, String>, String> {
    let mut map = BTreeMap::new();
    for (component, app) in &contract.apps {
        let image = app
            .image
            .clone()
            .ok_or_else(|| format!("missing resolved image for {component}"))?;
        map.insert(component.clone(), image);
    }
    Ok(map)
}
