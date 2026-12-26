use crate::app::{join_command, split_command, Volume};
use crate::host::Host;
use crate::name::Name;
use crate::port::SOCKET_RANGE;
use serde::{Deserialize, Serialize};
use serde_yaml::Value;
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_COMPOSE_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportNotice {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service: Option<String>,
    pub message: String,
}

impl ImportNotice {
    fn global(message: impl Into<String>) -> Self {
        ImportNotice {
            service: None,
            message: message.into(),
        }
    }

    fn for_service(service: impl Into<String>, message: impl Into<String>) -> Self {
        ImportNotice {
            service: Some(service.into()),
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImportedMember {
    pub name: String,
    pub kind: String,
    pub health: String,
    pub links: String,
    pub profile: String,
    pub image: String,
    pub port: String,
    pub target_port: String,
    pub command: String,
    pub mem: String,
    pub cpu: String,
    pub idle_timeout: String,
    pub cold_start_budget: String,
    pub health_path: String,
    pub volumes: Vec<Volume>,
    pub env_text: String,
    pub expose_route: bool,
    pub route_host: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComposeImportResult {
    pub deployment_suggestion: Option<String>,
    pub members: Vec<ImportedMember>,
    pub warnings: Vec<ImportNotice>,
    pub errors: Vec<ImportNotice>,
}

const UNSUPPORTED_KEYS: [&str; 12] = [
    "build",
    "entrypoint",
    "privileged",
    "cap_add",
    "devices",
    "network_mode",
    "extra_hosts",
    "secrets",
    "configs",
    "logging",
    "networks",
    "profiles",
];

pub fn import_compose(
    yaml: &str,
    deployment: &str,
    used_ports: &[u16],
    existing_names: &[String],
    dns_suffix: &str,
    max_members: usize,
) -> ComposeImportResult {
    let mut warnings = Vec::new();
    let mut errors = Vec::new();

    if yaml.len() > MAX_COMPOSE_BYTES {
        errors.push(ImportNotice::global(format!(
            "Compose YAML exceeds {MAX_COMPOSE_BYTES} bytes"
        )));
        return ComposeImportResult {
            deployment_suggestion: None,
            members: Vec::new(),
            warnings,
            errors,
        };
    }

    let doc: Value = match serde_yaml::from_str(yaml) {
        Ok(value) => value,
        Err(error) => {
            errors.push(ImportNotice::global(format!("Invalid YAML: {error}")));
            return ComposeImportResult {
                deployment_suggestion: None,
                members: Vec::new(),
                warnings,
                errors,
            };
        }
    };

    let Some(root) = doc.as_mapping() else {
        errors.push(ImportNotice::global("Compose document must be a YAML mapping"));
        return ComposeImportResult {
            deployment_suggestion: None,
            members: Vec::new(),
            warnings,
            errors,
        };
    };

    let deployment_suggestion = mapping_str(root, "name").map(sanitize_slug).filter(|s| !s.is_empty());

    let Some(services_val) = mapping_get(root, "services").and_then(Value::as_mapping) else {
        errors.push(ImportNotice::global("Missing top-level 'services' mapping"));
        return ComposeImportResult {
            deployment_suggestion,
            members: Vec::new(),
            warnings,
            errors,
        };
    };

    if services_val.is_empty() {
        errors.push(ImportNotice::global("No services defined under 'services'"));
        return ComposeImportResult {
            deployment_suggestion,
            members: Vec::new(),
            warnings,
            errors,
        };
    }

    if services_val.len() > max_members {
        errors.push(ImportNotice::global(format!(
            "Compose file defines {} services, which exceeds the {max_members}-app batch limit",
            services_val.len()
        )));
    }

    let deploy_prefix = sanitize_slug(deployment.trim());
    let mut reserved_names: BTreeSet<String> = existing_names.iter().cloned().collect();
    let mut name_map: BTreeMap<String, String> = BTreeMap::new();
    let mut ordered_services: Vec<(String, &serde_yaml::Mapping)> = Vec::new();

    for (k, v) in services_val {
        let Some(svc_key) = k.as_str() else {
            continue;
        };
        let Some(svc_map) = v.as_mapping() else {
            errors.push(ImportNotice::for_service(
                svc_key,
                "Service definition must be a YAML mapping",
            ));
            continue;
        };
        let candidate = build_app_name(&deploy_prefix, svc_key);
        let unique = make_unique_name(&candidate, &mut reserved_names);
        if unique != svc_key {
            warnings.push(ImportNotice::for_service(
                svc_key,
                format!("Mapped service name '{svc_key}' to '{unique}'"),
            ));
        }
        name_map.insert(svc_key.to_string(), unique);
        ordered_services.push((svc_key.to_string(), svc_map));
    }

    let mut reserved_ports: BTreeSet<u16> = used_ports.iter().copied().collect();
    let mut seen_hosts: BTreeSet<String> = BTreeSet::new();
    let mut members = Vec::new();

    for (svc_key, svc_map) in ordered_services {
        let app_name = name_map
            .get(&svc_key)
            .cloned()
            .unwrap_or_else(|| sanitize_slug(&svc_key));

        let unsupported: Vec<&str> = UNSUPPORTED_KEYS
            .iter()
            .copied()
            .filter(|key| mapping_get(svc_map, key).is_some())
            .collect();
        if !unsupported.is_empty() {
            warnings.push(ImportNotice::for_service(
                &svc_key,
                format!("Ignored unsupported keys: {}", unsupported.join(", ")),
            ));
        }

        let image = mapping_str(svc_map, "image").unwrap_or("").trim().to_string();
        if image.is_empty() {
            if mapping_get(svc_map, "build").is_some() {
                errors.push(ImportNotice::for_service(
                    &svc_key,
                    "uses build: — push or specify a pre-built image instead",
                ));
            } else {
                errors.push(ImportNotice::for_service(
                    &svc_key,
                    "missing required image field",
                ));
            }
        }

        let restart = mapping_str(svc_map, "restart").unwrap_or("").to_lowercase();
        let parsed_ports = parse_ports(mapping_get(svc_map, "ports"));
        let has_ports = !parsed_ports.is_empty();

        let (kind, mut health, port, target_port) = if has_ports {
            let (first_pub, first_target) = parsed_ports[0];
            if parsed_ports.len() > 1 {
                warnings.push(ImportNotice::for_service(
                    &svc_key,
                    format!(
                        "Declared {} ports; using first mapping ({}) and ignoring extras",
                        parsed_ports.len(),
                        format_port_pair(first_pub, first_target)
                    ),
                ));
            }
            let managed = match first_pub {
                Some(p) if SOCKET_RANGE.contains(&p) && !reserved_ports.contains(&p) => p,
                _ => match next_free_managed(&reserved_ports) {
                    Some(free) => free,
                    None => {
                        errors.push(ImportNotice::for_service(
                            &svc_key,
                            "no free managed ports left in 8100-8199",
                        ));
                        8100
                    }
                },
            };
            reserved_ports.insert(managed);
            let mapped_target = if first_target != managed + 1000 {
                first_target.to_string()
            } else {
                String::new()
            };
            if first_pub != Some(managed) || !mapped_target.is_empty() {
                warnings.push(ImportNotice::for_service(
                    &svc_key,
                    format!(
                        "Mapped ports {} to managed port {managed} -> container port {first_target}",
                        format_port_pair(first_pub, first_target)
                    ),
                ));
            }
            ("web".to_string(), "http".to_string(), managed, mapped_target)
        } else {
            let kind = if restart == "no" { "job" } else { "service" };
            let health = if kind == "job" { "none" } else { "tcp" };
            let expose_port = first_expose_port(mapping_get(svc_map, "expose"));
            let inferred = expose_port
                .or_else(|| env_port(mapping_get(svc_map, "environment")))
                .or_else(|| infer_port_from_image(&image));
            let base_port = match inferred {
                Some(p) => p,
                None => {
                    warnings.push(ImportNotice::for_service(
                        &svc_key,
                        "Could not infer service port; defaulted to 8080",
                    ));
                    8080
                }
            };
            let native = next_free_native(base_port, &reserved_ports);
            if native != base_port {
                warnings.push(ImportNotice::for_service(
                    &svc_key,
                    format!("Port {base_port} was already used; assigned {native}"),
                ));
            }
            reserved_ports.insert(native);
            (kind.to_string(), health.to_string(), native, String::new())
        };

        let mut health_path = "/healthz".to_string();
        if let Some(hc) = mapping_get(svc_map, "healthcheck").and_then(Value::as_mapping) {
            let disabled = mapping_get(hc, "disable").and_then(Value::as_bool).unwrap_or(false);
            if disabled {
                health = "none".to_string();
            } else if kind == "web" {
                if let Some(path) = extract_health_path(mapping_get(hc, "test")) {
                    health_path = path;
                } else if mapping_get(hc, "test").is_some() {
                    warnings.push(ImportNotice::for_service(
                        &svc_key,
                        "Custom healthcheck command ignored; using HTTP path check",
                    ));
                }
            } else if mapping_get(hc, "test").is_some() {
                warnings.push(ImportNotice::for_service(
                    &svc_key,
                    "Custom healthcheck command ignored; using TCP port check",
                ));
            }
        }

        let command = parse_command(mapping_get(svc_map, "command"), &svc_key, &mut warnings);

        let links = parse_depends_on(mapping_get(svc_map, "depends_on"), &name_map, &svc_key, &mut warnings)
            .join(", ");

        let env_text = parse_environment(
            mapping_get(svc_map, "environment"),
            &name_map,
            &svc_key,
            &mut warnings,
        );

        let volumes = parse_volumes(
            mapping_get(svc_map, "volumes"),
            &deploy_prefix,
            &svc_key,
            &mut warnings,
        );

        let (profile, default_mem) = infer_profile_and_mem(&image);
        let (mem, cpu) = parse_limits(
            mapping_get(svc_map, "deploy"),
            default_mem,
            &svc_key,
            &mut warnings,
        );

        let (expose_route, route_host) = if kind == "web" {
            parse_route_hints(
                svc_map,
                &app_name,
                dns_suffix,
                &mut seen_hosts,
                &svc_key,
                &mut warnings,
            )
        } else {
            (false, String::new())
        };

        members.push(ImportedMember {
            name: app_name,
            kind,
            health,
            links,
            profile: profile.to_string(),
            image,
            port: port.to_string(),
            target_port,
            command,
            mem,
            cpu,
            idle_timeout: "10m".to_string(),
            cold_start_budget: "15s".to_string(),
            health_path,
            volumes,
            env_text,
            expose_route,
            route_host,
        });
    }

    ComposeImportResult {
        deployment_suggestion,
        members,
        warnings,
        errors,
    }
}

fn mapping_get<'a>(map: &'a serde_yaml::Mapping, key: &str) -> Option<&'a Value> {
    map.get(Value::String(key.to_string()))
}

fn mapping_str<'a>(map: &'a serde_yaml::Mapping, key: &str) -> Option<&'a str> {
    mapping_get(map, key).and_then(Value::as_str)
}

fn sanitize_slug(raw: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in raw.chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_alphanumeric() {
            out.push(lower);
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

fn build_app_name(deploy_prefix: &str, svc_key: &str) -> String {
    let svc = sanitize_slug(svc_key);
    let combined = if deploy_prefix.is_empty() || svc.starts_with(&format!("{deploy_prefix}-")) {
        svc
    } else if svc.is_empty() {
        deploy_prefix.to_string()
    } else {
        format!("{deploy_prefix}-{svc}")
    };
    let mut trimmed = combined;
    if trimmed.len() > 32 {
        trimmed.truncate(32);
    }
    while trimmed.ends_with('-') {
        trimmed.pop();
    }
    if trimmed.is_empty() {
        "app".to_string()
    } else if !trimmed.chars().next().is_some_and(|c| c.is_ascii_lowercase()) {
        let mut prefixed = format!("a-{trimmed}");
        if prefixed.len() > 32 {
            prefixed.truncate(32);
            while prefixed.ends_with('-') {
                prefixed.pop();
            }
        }
        prefixed
    } else {
        trimmed
    }
}

fn make_unique_name(candidate: &str, reserved: &mut BTreeSet<String>) -> String {
    if Name::new(candidate).is_ok() && reserved.insert(candidate.to_string()) {
        return candidate.to_string();
    }
    for n in 2..=99 {
        let suffix = format!("-{n}");
        let max_base = 32usize.saturating_sub(suffix.len());
        let mut base = candidate.to_string();
        if base.len() > max_base {
            base.truncate(max_base);
        }
        while base.ends_with('-') {
            base.pop();
        }
        let next = format!("{base}{suffix}");
        if reserved.insert(next.clone()) {
            return next;
        }
    }
    candidate.to_string()
}

fn parse_ports(value: Option<&Value>) -> Vec<(Option<u16>, u16)> {
    let Some(seq) = value.and_then(Value::as_sequence) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in seq {
        match entry {
            Value::Number(num) => {
                if let Some(p) = num.as_u64().and_then(|v| u16::try_from(v).ok()).filter(|p| *p > 0) {
                    out.push((None, p));
                }
            }
            Value::String(raw) => {
                let cleaned = raw.trim().split('/').next().unwrap_or("");
                let parts: Vec<&str> = cleaned.split(':').collect();
                match parts.as_slice() {
                    [target] => {
                        if let Some(t) = target.trim().parse::<u16>().ok().filter(|p| *p > 0) {
                            out.push((None, t));
                        }
                    }
                    [published, target] => {
                        let p = published.trim().parse::<u16>().ok().filter(|v| *v > 0);
                        if let Some(t) = target.trim().parse::<u16>().ok().filter(|v| *v > 0) {
                            out.push((p, t));
                        }
                    }
                    [.., published, target] => {
                        let p = published.trim().parse::<u16>().ok().filter(|v| *v > 0);
                        if let Some(t) = target.trim().parse::<u16>().ok().filter(|v| *v > 0) {
                            out.push((p, t));
                        }
                    }
                    [] => {}
                }
            }
            Value::Mapping(map) => {
                let target = mapping_get(map, "target").and_then(value_to_u16).filter(|p| *p > 0);
                let published = mapping_get(map, "published").and_then(value_to_u16).filter(|p| *p > 0);
                if let Some(t) = target {
                    out.push((published, t));
                }
            }
            _ => {}
        }
    }
    out
}

fn value_to_u16(val: &Value) -> Option<u16> {
    match val {
        Value::Number(n) => n.as_u64().and_then(|v| u16::try_from(v).ok()),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

fn format_port_pair(published: Option<u16>, target: u16) -> String {
    match published {
        Some(p) => format!("{p}:{target}"),
        None => target.to_string(),
    }
}

fn next_free_managed(reserved: &BTreeSet<u16>) -> Option<u16> {
    SOCKET_RANGE.clone().find(|p| !reserved.contains(p))
}

fn next_free_native(preferred: u16, reserved: &BTreeSet<u16>) -> u16 {
    let start = if SOCKET_RANGE.contains(&preferred) {
        9000
    } else {
        preferred
    };
    if !reserved.contains(&start) && !SOCKET_RANGE.contains(&start) {
        return start;
    }
    for offset in 1u16..5000 {
        let candidate = start.saturating_add(offset);
        if candidate > 0 && !SOCKET_RANGE.contains(&candidate) && !reserved.contains(&candidate) {
            return candidate;
        }
    }
    start
}

fn first_expose_port(value: Option<&Value>) -> Option<u16> {
    value.and_then(Value::as_sequence)?.iter().find_map(|item| {
        match item {
            Value::Number(n) => n.as_u64().and_then(|v| u16::try_from(v).ok()).filter(|p| *p > 0),
            Value::String(s) => s
                .trim()
                .split('/')
                .next()
                .and_then(|p| p.parse::<u16>().ok())
                .filter(|p| *p > 0),
            _ => None,
        }
    })
}

fn env_port(value: Option<&Value>) -> Option<u16> {
    let raw = match value {
        Some(Value::Mapping(map)) => mapping_get(map, "PORT").and_then(|v| match v {
            Value::Number(n) => n.as_u64().map(|p| p.to_string()),
            Value::String(s) => Some(s.clone()),
            _ => None,
        }),
        Some(Value::Sequence(seq)) => seq.iter().find_map(|item| {
            let line = item.as_str()?;
            let (k, v) = line.split_once('=')?;
            (k.trim() == "PORT").then(|| v.trim().to_string())
        }),
        _ => None,
    }?;
    let mut dummy = Vec::new();
    let expanded = expand_env_defaults(&raw, "PORT", "", &mut dummy);
    expanded.trim().parse::<u16>().ok().filter(|p| *p > 0)
}

fn infer_port_from_image(image: &str) -> Option<u16> {
    let lower = image.to_ascii_lowercase();
    if lower.contains("postgres") {
        Some(5432)
    } else if lower.contains("redis") || lower.contains("valkey") {
        Some(6379)
    } else if lower.contains("mysql") || lower.contains("mariadb") {
        Some(3306)
    } else if lower.contains("mongo") {
        Some(27017)
    } else if lower.contains("memcached") {
        Some(11211)
    } else {
        None
    }
}

fn infer_profile_and_mem(image: &str) -> (&'static str, u32) {
    let lower = image.to_ascii_lowercase();
    if lower.contains("postgres")
        || lower.contains("mysql")
        || lower.contains("mariadb")
        || lower.contains("mongo")
    {
        ("generic", 256)
    } else {
        ("generic", 128)
    }
}

fn parse_command(value: Option<&Value>, svc_key: &str, warnings: &mut Vec<ImportNotice>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(raw)) => match split_command(raw.trim()) {
            Ok(args) => join_command(&args),
            Err(err) => {
                warnings.push(ImportNotice::for_service(
                    svc_key,
                    format!("Could not parse command ({err}); kept raw text"),
                ));
                raw.trim().to_string()
            }
        },
        Some(Value::Sequence(items)) => {
            let args: Vec<String> = items
                .iter()
                .filter_map(|item| match item {
                    Value::String(s) => Some(s.clone()),
                    Value::Number(n) => Some(n.to_string()),
                    Value::Bool(b) => Some(b.to_string()),
                    _ => None,
                })
                .collect();
            join_command(&args)
        }
        _ => String::new(),
    }
}

fn parse_depends_on(
    value: Option<&Value>,
    name_map: &BTreeMap<String, String>,
    svc_key: &str,
    warnings: &mut Vec<ImportNotice>,
) -> Vec<String> {
    let mut links = Vec::new();
    let deps: Vec<&str> = match value {
        Some(Value::Sequence(seq)) => seq.iter().filter_map(Value::as_str).collect(),
        Some(Value::Mapping(map)) => map.keys().filter_map(Value::as_str).collect(),
        _ => return links,
    };
    for dep in deps {
        if let Some(mapped) = name_map.get(dep) {
            links.push(mapped.clone());
        } else {
            warnings.push(ImportNotice::for_service(
                svc_key,
                format!("Ignored depends_on target '{dep}' (not defined in services)"),
            ));
        }
    }
    links
}

fn parse_environment(
    value: Option<&Value>,
    name_map: &BTreeMap<String, String>,
    svc_key: &str,
    warnings: &mut Vec<ImportNotice>,
) -> String {
    let mut pairs: Vec<(String, String)> = Vec::new();
    match value {
        Some(Value::Mapping(map)) => {
            for (k, v) in map {
                let Some(key) = k.as_str() else { continue };
                let val = match v {
                    Value::Null => String::new(),
                    Value::String(s) => s.clone(),
                    Value::Number(n) => n.to_string(),
                    Value::Bool(b) => b.to_string(),
                    _ => continue,
                };
                pairs.push((key.to_string(), val));
            }
        }
        Some(Value::Sequence(seq)) => {
            for item in seq {
                let Some(line) = item.as_str() else { continue };
                if let Some((k, v)) = line.split_once('=') {
                    pairs.push((k.trim().to_string(), v.to_string()));
                }
            }
        }
        _ => return String::new(),
    }

    let mut lines = Vec::new();
    for (key, raw_val) in pairs {
        let expanded = expand_env_defaults(&raw_val, &key, svc_key, warnings);
        let rewritten = rewrite_service_hosts(&expanded, name_map, &key, svc_key, warnings);
        lines.push(format!("{key}={rewritten}"));
    }
    lines.join("\n")
}

fn expand_env_defaults(
    raw: &str,
    env_key: &str,
    svc_key: &str,
    warnings: &mut Vec<ImportNotice>,
) -> String {
    let mut out = String::new();
    let mut rest = raw;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find('}') else {
            out.push_str(&rest[start..]);
            return out;
        };
        let expr = &after[..end];
        if let Some((_var, default)) = expr.split_once(":-") {
            out.push_str(default);
        } else if let Some((_var, default)) = expr.split_once('-') {
            out.push_str(default);
        } else {
            warnings.push(ImportNotice::for_service(
                svc_key,
                format!("Env var '{env_key}' uses unresolved placeholder '${{{expr}}}' — fill it in Secrets"),
            ));
            out.push_str(&rest[start..start + 2 + end + 1]);
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

fn rewrite_service_hosts(
    value: &str,
    name_map: &BTreeMap<String, String>,
    env_key: &str,
    svc_key: &str,
    warnings: &mut Vec<ImportNotice>,
) -> String {
    let mut current = value.to_string();
    for (raw_name, mapped_name) in name_map {
        if raw_name == mapped_name {
            continue;
        }
        if current == *raw_name {
            current = mapped_name.clone();
            warnings.push(ImportNotice::for_service(
                svc_key,
                format!("Rewrote {env_key} host '{raw_name}' -> '{mapped_name}'"),
            ));
            continue;
        }
        let mut changed = false;
        let bare_prefix = format!("{raw_name}:");
        if current.starts_with(&bare_prefix) {
            current = format!("{mapped_name}:{}", &current[bare_prefix.len()..]);
            changed = true;
        }
        for (prefix, suffix) in [
            ("://", ":"),
            ("://", "/"),
            ("@", ":"),
            ("@", "/"),
        ] {
            let needle = format!("{prefix}{raw_name}{suffix}");
            if current.contains(&needle) {
                let replacement = format!("{prefix}{mapped_name}{suffix}");
                current = current.replace(&needle, &replacement);
                changed = true;
            }
        }
        let url_end = format!("://{raw_name}");
        if current.ends_with(&url_end) {
            let prefix_len = current.len() - url_end.len();
            current.truncate(prefix_len);
            current.push_str(&format!("://{mapped_name}"));
            changed = true;
        }
        if changed {
            warnings.push(ImportNotice::for_service(
                svc_key,
                format!("Rewrote {env_key} reference '{raw_name}' -> '{mapped_name}'"),
            ));
        }
    }
    current
}

fn parse_volumes(
    value: Option<&Value>,
    deploy_prefix: &str,
    svc_key: &str,
    warnings: &mut Vec<ImportNotice>,
) -> Vec<Volume> {
    let Some(seq) = value.and_then(Value::as_sequence) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in seq {
        let (source, target, is_bind) = match entry {
            Value::String(spec) => {
                let parts: Vec<&str> = spec.split(':').collect();
                match parts.as_slice() {
                    [src, dst, ..] => {
                        let s = src.trim();
                        let bind = s.starts_with('.') || s.starts_with('/') || s.starts_with('~');
                        (s.to_string(), dst.trim().to_string(), bind)
                    }
                    _ => continue,
                }
            }
            Value::Mapping(map) => {
                let kind = mapping_str(map, "type").unwrap_or("volume");
                let src = mapping_str(map, "source").unwrap_or("").trim().to_string();
                let dst = mapping_str(map, "target").unwrap_or("").trim().to_string();
                let bind = kind == "bind"
                    || src.starts_with('.')
                    || src.starts_with('/')
                    || src.starts_with('~');
                (src, dst, bind)
            }
            _ => continue,
        };
        if target.is_empty() || source.is_empty() {
            continue;
        }
        if is_bind {
            warnings.push(ImportNotice::for_service(
                svc_key,
                format!("Skipped host bind mount '{source}:{target}' (only named volumes are supported)"),
            ));
            continue;
        }
        let clean = sanitize_slug(&source);
        let vol_name = if deploy_prefix.is_empty() || clean.starts_with(&format!("{deploy_prefix}-")) {
            clean
        } else {
            format!("{deploy_prefix}-{clean}")
        };
        out.push(Volume {
            name: vol_name,
            path: target,
        });
    }
    out
}

fn parse_limits(
    deploy: Option<&Value>,
    default_mem_mib: u32,
    svc_key: &str,
    warnings: &mut Vec<ImportNotice>,
) -> (String, String) {
    let limits = deploy
        .and_then(Value::as_mapping)
        .and_then(|d| mapping_get(d, "resources"))
        .and_then(Value::as_mapping)
        .and_then(|r| mapping_get(r, "limits"))
        .and_then(Value::as_mapping);

    let mut mem_mib = default_mem_mib;
    let mut cpu = "0.25".to_string();

    if let Some(limits) = limits {
        if let Some(raw_mem) = mapping_str(limits, "memory") {
            if let Some(parsed) = parse_compose_mem(raw_mem) {
                let clamped = parsed.max(128);
                if clamped != parsed {
                    warnings.push(ImportNotice::for_service(
                        svc_key,
                        format!("Raised memory limit from {parsed}MiB to generic profile floor 128MiB"),
                    ));
                }
                mem_mib = clamped;
            }
        }
        if let Some(raw_cpu) = mapping_get(limits, "cpus") {
            let cpu_str = match raw_cpu {
                Value::String(s) => Some(s.trim().to_string()),
                Value::Number(n) => Some(n.to_string()),
                _ => None,
            };
            if let Some(c) = cpu_str.and_then(|s| s.parse::<f32>().ok()).filter(|v| *v > 0.0 && *v <= 4.0) {
                cpu = c.to_string();
            }
        }
    }

    (format!("{mem_mib}MiB"), cpu)
}

fn parse_compose_mem(raw: &str) -> Option<u32> {
    let trimmed = raw.trim().to_ascii_lowercase();
    if let Some(v) = trimmed.strip_suffix("gib").or_else(|| trimmed.strip_suffix('g')) {
        v.trim().parse::<f32>().ok().map(|n| (n * 1024.0).round() as u32)
    } else if let Some(v) = trimmed.strip_suffix("mib").or_else(|| trimmed.strip_suffix('m')) {
        v.trim().parse::<f32>().ok().map(|n| n.round() as u32)
    } else if let Some(v) = trimmed.strip_suffix("kib").or_else(|| trimmed.strip_suffix('k')) {
        v.trim().parse::<f32>().ok().map(|n| (n / 1024.0).ceil().max(1.0) as u32)
    } else {
        trimmed.parse::<u32>().ok()
    }
}

fn extract_health_path(test: Option<&Value>) -> Option<String> {
    let joined = match test {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Sequence(seq)) => seq
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" "),
        _ => return None,
    };
    for token in joined.split_whitespace() {
        let cleaned = token.trim_matches(|c| matches!(c, '"' | '\'' | ',' | ')'));
        if let Some(pos) = cleaned.find("://") {
            let after = &cleaned[pos + 3..];
            if let Some(slash) = after.find('/') {
                let path = &after[slash..];
                if path.starts_with('/') {
                    return Some(path.to_string());
                }
            }
        }
    }
    None
}

fn parse_route_hints(
    svc_map: &serde_yaml::Mapping,
    app_name: &str,
    dns_suffix: &str,
    seen_hosts: &mut BTreeSet<String>,
    svc_key: &str,
    warnings: &mut Vec<ImportNotice>,
) -> (bool, String) {
    let mut expose = true;
    let mut custom_host: Option<String> = None;

    match mapping_get(svc_map, "labels") {
        Some(Value::Mapping(map)) => {
            if let Some(val) = mapping_get(map, "platformd.expose") {
                if let Some(b) = value_to_bool(val) {
                    expose = b;
                }
            }
            if let Some(host) = mapping_str(map, "platformd.host") {
                if !host.trim().is_empty() {
                    custom_host = Some(host.trim().to_string());
                }
            }
        }
        Some(Value::Sequence(seq)) => {
            for item in seq {
                let Some(line) = item.as_str() else { continue };
                if let Some((k, v)) = line.split_once('=') {
                    match k.trim() {
                        "platformd.expose" => {
                            if let Some(b) = str_to_bool(v.trim()) {
                                expose = b;
                            }
                        }
                        "platformd.host" => {
                            if !v.trim().is_empty() {
                                custom_host = Some(v.trim().to_string());
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        _ => {}
    }

    if let Some(ext) = mapping_get(svc_map, "x-platformd").and_then(Value::as_mapping) {
        if let Some(val) = mapping_get(ext, "expose") {
            if let Some(b) = value_to_bool(val) {
                expose = b;
            }
        }
        if let Some(host) = mapping_str(ext, "host") {
            if !host.trim().is_empty() {
                custom_host = Some(host.trim().to_string());
            }
        }
    }

    if !expose {
        return (false, String::new());
    }

    let final_host = match custom_host {
        Some(raw) => match Host::new(raw.clone()) {
            Ok(host) => host.to_string(),
            Err(err) => {
                warnings.push(ImportNotice::for_service(
                    svc_key,
                    format!("Invalid domain '{raw}' ({err}); falling back to default host"),
                ));
                String::new()
            }
        },
        None => String::new(),
    };

    let effective_host = if !final_host.is_empty() {
        final_host.clone()
    } else if !dns_suffix.is_empty() {
        format!("{app_name}.{dns_suffix}")
    } else {
        app_name.to_string()
    };

    if !seen_hosts.insert(effective_host.clone()) {
        warnings.push(ImportNotice::for_service(
            svc_key,
            format!("Duplicate public domain '{effective_host}' across imported services"),
        ));
    }

    (true, final_host)
}

fn value_to_bool(val: &Value) -> Option<bool> {
    match val {
        Value::Bool(b) => Some(*b),
        Value::String(s) => str_to_bool(s.trim()),
        _ => None,
    }
}

fn str_to_bool(s: &str) -> Option<bool> {
    match s.to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" => Some(true),
        "false" | "0" | "no" => Some(false),
        _ => None,
    }
}
