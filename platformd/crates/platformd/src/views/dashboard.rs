use std::fmt::Write as _;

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
    pub path: String,
    pub area: String,
    pub max_label: String,
    pub min_label: String,
    pub has_data: bool,
    pub y_max: f32,
    pub y_min: f32,
    pub points: Vec<ChartPoint>,
}

impl Chart {
    pub fn build(
        history: &crate::history::History,
        value: impl Fn(crate::history::Point) -> f32,
        width: f32,
        height: f32,
    ) -> Self {
        Chart::build_detailed(history, value, |_| None, width, height, (0.0, 0.0))
    }

    pub fn build_with_domain(
        history: &crate::history::History,
        value: impl Fn(crate::history::Point) -> f32,
        width: f32,
        height: f32,
        domain: (f32, f32),
    ) -> Self {
        Chart::build_detailed(history, value, |_| None, width, height, domain)
    }

    pub fn build_detailed(
        history: &crate::history::History,
        value: impl Fn(crate::history::Point) -> f32,
        detail: impl Fn(crate::history::Point) -> Option<String>,
        width: f32,
        height: f32,
        domain: (f32, f32),
    ) -> Self {
        let series = history
            .points()
            .iter()
            .map(|point| ChartPoint {
                at: point.at,
                value: value(*point),
                detail: detail(*point),
            })
            .collect::<Vec<_>>();
        if series.len() < 2 {
            return Chart::default();
        }
        let (min, max) = match domain {
            (low, high) if high > low => (low, high),
            _ => {
                let max = series
                    .iter()
                    .map(|p| p.value)
                    .fold(0.0f32, f32::max)
                    .max(1.0);
                let min = series
                    .iter()
                    .map(|p| p.value)
                    .fold(f32::MAX, f32::min)
                    .min(max);
                (min, max)
            }
        };
        let span = (max - min).max(0.0001);
        let step = width
            / crate::runtime::metrics::count_as_f32(
                u64::try_from(series.len() - 1).unwrap_or(u64::MAX),
            );
        let mut path = String::new();
        for (index, point) in series.iter().enumerate() {
            let x = crate::runtime::metrics::count_as_f32(u64::try_from(index).unwrap_or(u64::MAX))
                * step;
            let y = height - ((point.value - min) / span) * height;
            if index == 0 {
                let _ = write!(path, "M{x:.1},{y:.1}");
            } else {
                let _ = write!(path, " L{x:.1},{y:.1}");
            }
        }
        let area = format!("{path} L{width:.1},{height:.1} L0,{height:.1} Z");
        Chart {
            path,
            area,
            max_label: format_value(max),
            min_label: format_value(min),
            has_data: true,
            y_max: max,
            y_min: min,
            points: series,
        }
    }
}

fn format_value(value: f32) -> String {
    if (value.round() - value).abs() < 0.05 {
        format!("{value:.0}")
    } else {
        format!("{value:.1}")
    }
}

fn memory_band(history: &crate::history::History) -> (f32, f32) {
    let values = history
        .points()
        .iter()
        .map(|point| point.memory_percent())
        .collect::<Vec<_>>();
    if values.len() < 2 {
        return (0.0, 0.0);
    }
    let low = values.iter().copied().fold(f32::MAX, f32::min);
    let high = values.iter().copied().fold(0.0f32, f32::max);
    let pad = ((high - low) * 0.25).max(1.0);
    ((low - pad).max(0.0), (high + pad).min(100.0))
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
            600.0,
            90.0,
            memory_band(history),
        ),
        requests_chart: Chart::build(
            history,
            |point| crate::runtime::metrics::count_as_f32(point.requests_delta),
            600.0,
            90.0,
        ),
    }
}

fn format_mib(kib: u64) -> String {
    if kib == 0 {
        return "-".into();
    }
    let mib = crate::runtime::metrics::count_as_f64(kib) / 1024.0;
    if mib >= 1024.0 {
        format!("{:.1} GiB", mib / 1024.0)
    } else {
        format!("{mib:.0} MiB")
    }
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
