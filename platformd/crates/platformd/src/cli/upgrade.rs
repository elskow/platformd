use std::time::Duration;

const DEFAULT_REPO: &str = "elskow/platformd";

#[derive(serde::Deserialize)]
struct Release {
    tag_name: String,
    html_url: Option<String>,
}

pub(super) fn run(args: &[String]) -> i32 {
    let mut check_only = false;
    let mut repo = DEFAULT_REPO.to_string();
    let mut version: Option<String> = None;

    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == "--check" {
            check_only = true;
        } else if let Some(val) = arg.strip_prefix("--repo=") {
            repo = val.to_string();
        } else if arg == "--repo" {
            let Some(val) = iter.next() else {
                eprintln!("platformd: --repo requires <owner/repo>");
                return 2;
            };
            repo.clone_from(val);
        } else if let Some(val) = arg.strip_prefix("--version=") {
            version = Some(val.to_string());
        } else if arg == "--version" {
            let Some(val) = iter.next() else {
                eprintln!("platformd: --version requires <tag>");
                return 2;
            };
            version = Some(val.clone());
        } else if arg == "--help" || arg == "-h" {
            println!("Usage: platformd upgrade [--check] [--version <tag>] [--repo <owner/repo>]");
            return 0;
        } else {
            eprintln!("platformd: unknown upgrade flag {arg:?}");
            return 2;
        }
    }

    let current = env!("CARGO_PKG_VERSION");
    if check_only {
        return check_latest(&repo, current);
    }

    let tag_flag = version
        .as_deref()
        .map_or_default(|v| format!(" --version {v}"));
    println!("Current version: {current}");
    println!("To upgrade both platformd and platform-nginx atomically (version-locked):");
    println!(
        "  curl -fsSL https://raw.githubusercontent.com/{repo}/main/scripts/install.sh | sudo bash -s -- --upgrade{tag_flag}"
    );
    println!("On NixOS, run `nix flake update` and rebuild your system configuration.");
    0
}

fn check_latest(repo: &str, current: &str) -> i32 {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .build();
    let agent = ureq::Agent::new_with_config(config);
    let response = agent
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .header(
            "User-Agent",
            concat!("platformd/", env!("CARGO_PKG_VERSION")),
        )
        .call();

    let mut res = match response {
        Ok(res) => res,
        Err(err) => {
            eprintln!("platformd: could not check {url}: {err}");
            return 1;
        }
    };
    let body = match res.body_mut().read_to_string() {
        Ok(body) => body,
        Err(err) => {
            eprintln!("platformd: failed to read release response: {err}");
            return 1;
        }
    };
    let release: Release = match serde_json::from_str(&body) {
        Ok(rel) => rel,
        Err(err) => {
            eprintln!("platformd: invalid release JSON: {err}");
            return 1;
        }
    };
    let latest = release.tag_name.trim_start_matches('v');
    if latest == current {
        println!("platformd {current} is up to date.");
    } else {
        println!("Update available: {current} -> {}", release.tag_name);
        if let Some(link) = release.html_url {
            println!("Release notes: {link}");
        }
        println!(
            "Run: curl -fsSL https://raw.githubusercontent.com/{repo}/main/scripts/install.sh | sudo bash -s -- --upgrade"
        );
    }
    0
}
