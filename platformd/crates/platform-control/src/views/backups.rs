use askama::Template;

#[derive(Template)]
#[template(path = "backups.html")]
pub struct BackupsPage {
    pub viewer: Option<String>,
    pub viewer_initial: String,
    pub csrf: String,
    pub active: &'static str,
    pub can_administer: bool,
    pub can_audit: bool,
    pub can_operate: bool,
    pub rows: Vec<BackupRow>,
    pub notice: Option<String>,
    pub error: Option<String>,
}

pub struct BackupRow {
    pub workload: String,
    pub hour: u8,
    pub keep: u32,
    pub volumes: String,
    pub last_run: String,
    pub archives: usize,
}

impl BackupsPage {
    pub fn build(
        nav: crate::views::Nav,
        plans: &[crate::backup::BackupPlan],
        state: &platform_runtime::workloads::State,
        root: &std::path::Path,
        can_operate: bool,
        notice: Option<String>,
        error: Option<String>,
    ) -> Self {
        BackupsPage {
            viewer: nav.viewer,
            viewer_initial: nav.viewer_initial,
            csrf: nav.csrf,
            active: nav.active,
            can_administer: nav.can_administer,
            can_audit: nav.can_audit,
            can_operate,
            rows: plans
                .iter()
                .map(|plan| BackupRow {
                    workload: plan.name.clone(),
                    hour: plan.hour,
                    keep: plan.keep,
                    volumes: if plan.volumes.is_empty() {
                        "none".into()
                    } else {
                        plan.volumes.join(", ")
                    },
                    last_run: match state.backups.get(&plan.name) {
                        Some(at) => format_since(*at),
                        None => "never".into(),
                    },
                    archives: count_archives(root, &plan.name),
                })
                .collect(),
            notice,
            error,
        }
    }
}

fn count_archives(root: &std::path::Path, name: &str) -> usize {
    std::fs::read_dir(root.join(name))
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "gz"))
                .count()
        })
        .unwrap_or(0)
}

fn format_since(at: u64) -> String {
    let age = crate::unix_now().saturating_sub(at);
    match age {
        0..=59 => format!("{age}s ago"),
        60..=3599 => format!("{}m ago", age / 60),
        3600..=86_399 => format!("{}h ago", age / 3600),
        _ => format!("{}d ago", age / 86_400),
    }
}
