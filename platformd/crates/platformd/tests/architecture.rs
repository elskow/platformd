use std::path::{Path, PathBuf};

fn source_files(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return files;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            files.extend(source_files(&path));
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            files.push(path);
        }
    }
    files
}

fn imports(path: &Path) -> Vec<String> {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    raw.lines()
        .filter_map(|line| {
            let line = line.trim();
            let rest = line.strip_prefix("use crate::")?;
            let module = rest
                .split(|c: char| !c.is_alphanumeric() && c != '_')
                .next()?
                .to_string();
            Some(module)
        })
        .collect()
}

fn src() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

fn top_level_module(path: &Path, root: &Path) -> String {
    let relative = path.strip_prefix(root).unwrap_or(path);
    relative
        .components()
        .next()
        .map_or_default(|component| component.as_os_str().to_string_lossy().to_string())
        .trim_end_matches(".rs")
        .to_string()
}

#[test]
fn views_never_depend_on_transport_or_handlers() {
    let root = src();
    for file in source_files(&root.join("views")) {
        for module in imports(&file) {
            assert!(
                !matches!(module.as_str(), "transport" | "handler"),
                "{} imports crate::{module}, but views sit below both",
                file.display()
            );
        }
    }
}

#[test]
fn context_never_depends_on_transport_or_handlers() {
    for module in imports(&src().join("context.rs")) {
        assert!(
            !matches!(module.as_str(), "transport" | "handler"),
            "context imports crate::{module}; it must stay below them"
        );
    }
}

#[test]
fn transport_never_depends_on_handlers() {
    let root = src();
    for file in source_files(&root.join("transport")) {
        for module in imports(&file) {
            assert_ne!(
                module,
                "handler",
                "{} imports crate::handler; transport receives a Router fn instead",
                file.display()
            );
        }
    }
}

#[test]
fn no_file_grows_into_a_god_module() {
    let root = src();
    let mut offenders = Vec::new();
    for file in source_files(&root) {
        let Ok(raw) = std::fs::read_to_string(&file) else {
            continue;
        };
        let lines = raw.lines().count();
        if lines > 500 {
            offenders.push(format!(
                "{} ({} lines)",
                file.strip_prefix(&root).unwrap_or(&file).display(),
                lines
            ));
        }
    }
    assert!(
        offenders.is_empty(),
        "split these modules:\n{}",
        offenders.join("\n")
    );
}

#[test]
fn every_top_level_module_is_registered() {
    let root = src();
    let lib = std::fs::read_to_string(root.join("lib.rs")).expect("lib.rs");
    let declared = lib
        .lines()
        .filter_map(|line| line.trim().strip_prefix("pub mod "))
        .map(|name| name.trim_end_matches(';').to_string())
        .collect::<Vec<_>>();
    for entry in std::fs::read_dir(&root).expect("src") {
        let path = entry.expect("entry").path();
        let name = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_default()
            .to_string();
        if name == "lib" || name == "main" || name == "mod" {
            continue;
        }
        let visible = path.is_dir() || path.extension().is_some_and(|ext| ext == "rs");
        if visible {
            assert!(
                declared.contains(&name),
                "{name} exists under src/ but lib.rs does not declare it"
            );
        }
    }
}

#[test]
fn the_layering_has_no_cycle() {
    let root = src();
    let rank = |module: &str| -> Option<u8> {
        match module {
            "views" => Some(0),
            "context" => Some(1),
            "transport" => Some(2),
            "handler" => Some(3),
            _ => None,
        }
    };
    for file in source_files(&root) {
        let from = top_level_module(&file, &root);
        let Some(layer) = rank(&from) else {
            continue;
        };
        for module in imports(&file) {
            let Some(target) = rank(&module) else {
                continue;
            };
            assert!(
                target <= layer || from == module,
                "{} sits in layer {from} but imports {module}, which is above it",
                file.display()
            );
        }
    }
}

#[test]
fn platform_domain_stays_pure() {
    let core = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .join("platform-domain/src");
    let forbidden = ["std::fs", "std::process", "std::os::unix", "std::net"];
    let mut offenders = Vec::new();
    for file in source_files(&core) {
        let Ok(raw) = std::fs::read_to_string(&file) else {
            continue;
        };
        for needle in forbidden {
            if raw.contains(needle) {
                offenders.push(format!(
                    "{} uses {needle}",
                    file.strip_prefix(&core).unwrap_or(&file).display()
                ));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "platform-domain must not touch the machine:\n{}",
        offenders.join("\n")
    );
}

/// Handlers and views decide *what* to do; the machine access lives elsewhere.
/// This is the wall that keeps request code testable without a node.
#[test]
fn handlers_and_views_never_touch_the_machine() {
    let root = src();
    let forbidden = [
        "Command::new",
        "std::process",
        "std::fs::write",
        "std::fs::create_dir_all",
        "std::fs::remove_file",
        "std::fs::rename",
        "TcpListener",
    ];
    let mut offenders = Vec::new();
    for dir in ["handler", "views"] {
        for file in source_files(&root.join(dir)) {
            let Ok(raw) = std::fs::read_to_string(&file) else {
                continue;
            };
            for needle in forbidden {
                if raw.contains(needle) {
                    offenders.push(format!(
                        "{} uses {needle}",
                        file.strip_prefix(&root).unwrap_or(&file).display()
                    ));
                }
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "request code must go through `effects`/`adapters`, not the machine:\n{}",
        offenders.join("\n")
    );
}

/// Request code gets paths from `Api`'s accessors and operations from its handles;
/// it never sees the node's root or its path bag. A handler that can name a file
/// can bypass the store, the audit log or the 0600 bits on either.
#[test]
fn request_code_never_names_a_path() {
    let root = src();
    let forbidden = ["api.home", "api.config.paths", "self.home"];
    let mut offenders = Vec::new();
    for dir in ["handler", "views"] {
        for file in source_files(&root.join(dir)) {
            let Ok(raw) = std::fs::read_to_string(&file) else {
                continue;
            };
            for needle in forbidden {
                if raw.contains(needle) {
                    offenders.push(format!(
                        "{} uses {needle}",
                        file.strip_prefix(&root).unwrap_or(&file).display()
                    ));
                }
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "ask `Api` for the path it owns; do not build one:\n{}",
        offenders.join("\n")
    );
}

/// `effects` declares capabilities. An implementation there would make the seam
/// untestable and smuggle the machine back into the trait layer.
#[test]
fn effects_declare_only_traits() {
    let root = src().join("effects");
    let forbidden = ["std::process", "std::fs", "std::net", "Command::new"];
    let mut offenders = Vec::new();
    for file in source_files(&root) {
        let Ok(raw) = std::fs::read_to_string(&file) else {
            continue;
        };
        for needle in forbidden {
            if raw.contains(needle) {
                offenders.push(format!(
                    "{} uses {needle}",
                    file.strip_prefix(&root).unwrap_or(&file).display()
                ));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "`effects` must declare capabilities, not implement them:\n{}",
        offenders.join("\n")
    );
}

/// Backups are orchestration: planning, due-time and retention. Archiving is an
/// adapter's job, so this file must not spawn anything again.
#[test]
fn backup_delegates_its_effect() {
    let raw = std::fs::read_to_string(src().join("backup.rs")).expect("backup.rs");
    assert!(
        !raw.contains("Command::new") && !raw.contains("std::process"),
        "backup.rs must call the Snapshots effect, not spawn podman itself"
    );
}

fn inline_test_region(raw: &str) -> &str {
    match raw.find("#[cfg(test)]") {
        Some(at) => &raw[at..],
        None => "",
    }
}

#[test]
fn no_fs_in_inline_tests() {
    let root = src();
    let forbidden = [
        "temp_dir",
        "std::fs::",
        "Command::new",
        "TcpListener",
        "include_str!",
        "CARGO_MANIFEST_DIR",
    ];
    let mut offenders = Vec::new();
    for file in source_files(&root) {
        let Ok(raw) = std::fs::read_to_string(&file) else {
            continue;
        };
        let region = inline_test_region(&raw);
        for needle in forbidden {
            if region.contains(needle) {
                offenders.push(format!(
                    "{} inline tests reach for {needle}",
                    file.strip_prefix(&root).unwrap_or(&file).display()
                ));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "these need a machine, so they belong in tests/:\n{}",
        offenders.join("\n")
    );
}

#[test]
fn inline_tests_stay_small() {
    let root = src();
    let mut offenders = Vec::new();
    for file in source_files(&root) {
        let Ok(raw) = std::fs::read_to_string(&file) else {
            continue;
        };
        let region = inline_test_region(&raw);
        if region.is_empty() {
            continue;
        }
        let total = raw.lines().count();
        let tests = region.lines().count();
        if tests * 5 > total * 2 || tests > 130 {
            offenders.push(format!(
                "{} ({tests} of {total} lines are tests)",
                file.strip_prefix(&root).unwrap_or(&file).display()
            ));
        }
    }
    assert!(
        offenders.is_empty(),
        "move these to tests/; inline tests are for pure functions, not suites:\n{}",
        offenders.join("\n")
    );
}
