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
        .map(|component| component.as_os_str().to_string_lossy().to_string())
        .unwrap_or_default()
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

/// The crate boundary is only real if `platform-core` cannot reach the machine.
/// If this fails, a filesystem read or a process spawn leaked back into the
/// domain crate — move it to `platform-runtime` instead of relaxing the rule.
#[test]
fn platform_core_stays_pure() {
    let core = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .join("platform-core/src");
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
        "platform-core must not touch the machine:\n{}",
        offenders.join("\n")
    );
}
