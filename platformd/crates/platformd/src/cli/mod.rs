mod upgrade;

use crate::runtime::config::Config;
use crate::runtime::spec_file::SpecFile;
use platform_domain::{render_fleet, RouteSource};
use std::path::Path;

pub fn run(args: &[String], config: &Config, home: &Path) -> Option<i32> {
    match (
        args.first().map(String::as_str),
        args.get(1).map(String::as_str),
    ) {
        (Some("routes"), Some("adopt")) => Some(adopt(config, home, &args[2..])),
        (Some("upgrade"), _) => Some(upgrade::run(&args[1..])),
        _ => None,
    }
}

fn adopt(config: &Config, home: &Path, flags: &[String]) -> i32 {
    let check = flags.iter().any(|flag| flag == "--check");
    let spec = SpecFile::open(config, home);
    let raw = match spec.read() {
        Ok(raw) => raw,
        Err(error) => {
            eprintln!("platformd: {error}");
            return 1;
        }
    };
    let mut fleet = match platform_domain::parse_fleet(&raw) {
        Ok(fleet) => fleet,
        Err(error) => {
            eprintln!("platformd: {error}");
            return 1;
        }
    };
    let mut added = Vec::new();
    for app in &fleet.apps {
        if !app.exposes_route() {
            continue;
        }
        if fleet.routes.iter().any(|route| route.name == app.name) {
            continue;
        }
        added.push(app.name.clone());
        fleet.routes.push(RouteSource {
            name: app.name.clone(),
            host: None,
            disabled: false,
        });
    }
    if check {
        for name in &added {
            println!("would adopt {name}");
        }
        return i32::from(!added.is_empty());
    }
    if added.is_empty() {
        return 0;
    }
    if let Err(error) = spec.write(&render_fleet(&fleet.apps, &fleet.projects, &fleet.routes)) {
        eprintln!("platformd: {error}");
        return 1;
    }
    for name in &added {
        println!("adopted {name}");
    }
    0
}
