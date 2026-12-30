#[derive(Debug, Clone, Default)]
pub struct Dashboard {
    pub attention: Vec<WorkloadRow>,
    pub attention_total: usize,
}

impl Dashboard {
    pub fn build(state: &crate::runtime::workloads::State) -> Self {
        let workloads = rows(state);
        let attention = workloads
            .iter()
            .filter(|workload| !workload.remedy.is_empty())
            .cloned()
            .collect();
        Dashboard {
            attention,
            attention_total: workloads.len(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct Summary {
    pub running: usize,
    pub asleep: usize,
    pub failed: usize,
    pub unconfigured: usize,
    pub total: usize,
    pub memory_used: String,
    pub memory_total: String,
    pub memory_percent: String,
    pub memory_bar_percent: f32,
    pub memory_spark: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub swap_used: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub swap_total: Option<String>,
    pub load_one: String,
    pub load_five: String,
    pub load_fifteen: String,
    pub load_percent: f32,
    pub load_spark: String,
    pub requests_spark: String,
    pub requests_window: String,
    pub window_minutes: String,
    pub active_connections: String,
    pub uptime: String,
    pub samples: String,
    pub has_history: bool,
    pub has_nginx: bool,
    pub memory_chart: Chart,
    pub requests_chart: Chart,
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct ChartPoint {
    pub at: u64,
    pub value: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct Chart {
    pub has_data: bool,
    pub points: Vec<ChartPoint>,
}

impl Chart {
    pub fn build(
        history: &crate::history::History,
        value: impl Fn(crate::history::Point) -> f32,
    ) -> Self {
        Self::build_detailed(history, value, |_| None)
    }

    pub fn build_detailed(
        history: &crate::history::History,
        value: impl Fn(crate::history::Point) -> f32,
        detail: impl Fn(crate::history::Point) -> Option<String>,
    ) -> Self {
        if history.points().len() < 2 {
            return Chart::default();
        }
        let points = history
            .points()
            .iter()
            .map(|point| ChartPoint {
                at: point.at,
                value: value(*point),
                detail: detail(*point),
            })
            .collect();
        Chart {
            has_data: true,
            points,
        }
    }
}

fn push_u128(out: &mut String, mut value: u128) {
    if value == 0 {
        out.push('0');
        return;
    }
    let mut digits = [0_u8; 39];
    let mut len = 0;
    while value > 0 {
        digits[len] = b'0' + u8::try_from(value % 10).unwrap_or(0);
        value /= 10;
        len += 1;
    }
    for &digit in digits[..len].iter().rev() {
        out.push(char::from(digit));
    }
}

pub fn summarise(
    state: &crate::runtime::workloads::State,
    history: &crate::history::History,
    nginx: Option<crate::runtime::metrics::Nginx>,
    memory: crate::runtime::metrics::Memory,
    load: crate::runtime::metrics::Load,
    uptime: crate::runtime::metrics::Uptime,
) -> Summary {
    let counts = crate::runtime::workloads::count_lifecycles(state.lifecycles());
    let recent = history.points().iter().rev().take(10).collect::<Vec<_>>();
    let requests_recent = recent.iter().map(|point| point.requests_delta).sum::<u64>();
    let span_secs = match (recent.last(), recent.first()) {
        (Some(oldest), Some(newest)) if newest.at > oldest.at => newest.at - oldest.at,
        _ => 0,
    };
    let window_minutes = if span_secs == 0 {
        "no window yet".to_string()
    } else if span_secs < 120 {
        format!("{span_secs}s")
    } else {
        format!("{}m", span_secs / 60)
    };
    Summary {
        running: counts.running,
        asleep: counts.asleep,
        failed: counts.failed,
        unconfigured: counts.unconfigured,
        total: counts.total,
        memory_used: format_mib(memory.used_kib()),
        memory_total: format_mib(memory.total_kib),
        memory_percent: format!("{:.0}%", memory.used_percent()),
        memory_bar_percent: memory.used_percent().clamp(0.0, 100.0),
        memory_spark: history.spark(super::super::history::Point::memory_percent, 40),
        swap_used: (memory.swap_total_kib > 0).then(|| {
            if memory.swap_used_kib() == 0 {
                "0 MiB".to_string()
            } else {
                format_mib(memory.swap_used_kib())
            }
        }),
        swap_total: (memory.swap_total_kib > 0).then(|| format_mib(memory.swap_total_kib)),
        load_one: format!("{:.2}", load.one),
        load_five: format!("{:.2}", load.five),
        load_fifteen: format!("{:.2}", load.fifteen),
        load_percent: (load.one * 100.0).clamp(0.0, 100.0),
        load_spark: history.spark(|point| point.cpu_load, 40),
        requests_spark: history.spark(
            |point| crate::runtime::metrics::count_as_f32(point.requests_delta),
            40,
        ),
        requests_window: requests_recent.to_string(),
        window_minutes,
        active_connections: nginx.map_or_else(|| "-".into(), |nginx| nginx.active.to_string()),
        uptime: format_uptime(uptime.seconds),
        samples: history.points().len().to_string(),
        has_history: !history.is_empty(),
        has_nginx: nginx.is_some(),
        memory_chart: Chart::build_detailed(
            history,
            super::super::history::Point::memory_percent,
            |point| Some(format_mib(point.memory_used_kib)),
        ),
        requests_chart: Chart::build(
            history,
            |point| crate::runtime::metrics::count_as_f32(point.requests_delta),
        ),
    }
}

fn format_mib(kib: u64) -> String {
    if kib == 0 {
        return "-".into();
    }
    let kib = u128::from(kib);
    let mut out = String::with_capacity(16);
    if kib >= 1_048_576 {
        let tenths = (kib * 10 + 524_288) / 1_048_576;
        push_u128(&mut out, tenths / 10);
        out.push('.');
        out.push(char::from(b'0' + u8::try_from(tenths % 10).unwrap_or(0)));
        out.push_str(" GiB");
    } else {
        let whole = (kib + 512) / 1024;
        push_u128(&mut out, whole);
        out.push_str(" MiB");
    }
    out
}

fn format_uptime(seconds: u64) -> String {
    if seconds == 0 {
        return "-".into();
    }
    let days = seconds / 86_400;
    let hours = (seconds % 86_400) / 3_600;
    let minutes = (seconds % 3_600) / 60;
    if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else {
        format!("{minutes}m")
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct WorkloadRow {
    pub name: String,
    pub lifecycle: &'static str,
    pub remedy: String,
    pub detail: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deployment: Option<String>,
}

fn rows(state: &crate::runtime::workloads::State) -> Vec<WorkloadRow> {
    state
        .workloads
        .iter()
        .map(|(name, workload)| {
            let guidance = crate::views::guidance::for_workload(workload);
            WorkloadRow {
                name: name.clone(),
                lifecycle: workload.lifecycle.as_str(),
                remedy: guidance.remedy_text(),
                detail: guidance.detail_text(),
                deployment: workload.deployment.clone(),
            }
        })
        .collect()
}
