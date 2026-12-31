use crate::runtime::metrics::Sample;
use std::collections::VecDeque;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

pub const SAMPLE_CAPACITY: usize = 180;

const BLOCKS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Point {
    pub at: u64,
    pub cpu_load: f32,
    pub memory_used_kib: u64,
    pub memory_total_kib: u64,
    pub requests_delta: u64,
    pub nginx_requests: u64,
}

impl Point {
    pub fn memory_percent(self) -> f32 {
        if self.memory_total_kib == 0 {
            return 0.0;
        }
        crate::runtime::metrics::count_as_f32(self.memory_used_kib)
            / crate::runtime::metrics::count_as_f32(self.memory_total_kib)
            * 100.0
    }
}

#[derive(Debug, Default, Clone)]
pub struct History {
    points: VecDeque<Point>,
    revision: u64,
}

impl PartialEq for History {
    fn eq(&self, other: &Self) -> bool {
        self.points == other.points
    }
}

impl History {
    pub fn load(path: &Path) -> Self {
        let Ok(raw) = std::fs::read_to_string(path) else {
            return History::default();
        };
        let mut points = VecDeque::new();
        for line in raw.lines() {
            let fields = line.split_whitespace().collect::<Vec<_>>();
            if fields.len() < 5 {
                continue;
            }
            let (
                Ok(at),
                Ok(cpu_load),
                Ok(memory_used_kib),
                Ok(memory_total_kib),
                Ok(requests_delta),
            ) = (
                fields[0].parse(),
                fields[1].parse(),
                fields[2].parse(),
                fields[3].parse(),
                fields[4].parse(),
            )
            else {
                continue;
            };
            let point = Point {
                at,
                cpu_load,
                memory_used_kib,
                memory_total_kib,
                requests_delta,
                nginx_requests: fields.get(5).and_then(|v| v.parse().ok()).unwrap_or(0),
            };
            points.push_back(point);
        }
        while points.len() > SAMPLE_CAPACITY {
            points.pop_front();
        }
        History {
            points,
            revision: 0,
        }
    }

    pub fn record(&mut self, point: Point) {
        self.points.push_back(point);
        while self.points.len() > SAMPLE_CAPACITY {
            self.points.pop_front();
        }
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn store(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let body = self.points.iter().fold(String::new(), |mut body, p| {
            let _ = writeln!(
                body,
                "{} {:.2} {} {} {} {}",
                p.at,
                p.cpu_load,
                p.memory_used_kib,
                p.memory_total_kib,
                p.requests_delta,
                p.nginx_requests
            );
            body
        });
        crate::runtime::atomic::write_atomic_derived(path, body.as_bytes())
    }

    pub fn points(&self) -> &VecDeque<Point> {
        &self.points
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn latest(&self) -> Option<Point> {
        self.points.back().copied()
    }

    pub fn spark(&self, value: fn(Point) -> f32, width: usize) -> String {
        let start = self.points.len().saturating_sub(width);
        let points = self.points.iter().skip(start);
        let max = points
            .clone()
            .map(|point| value(*point))
            .fold(0.0f32, f32::max)
            .max(1.0);
        points
            .map(|point| {
                let ratio = (value(*point) / max).clamp(0.0, 1.0);
                #[expect(
                    clippy::as_conversions,
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "ratio is clamped to 0.0..=1.0, so the cast cannot truncate or go negative"
                )]
                let index = ((ratio * 7.0).round() as usize).min(7);
                BLOCKS[index]
            })
            .collect()
    }
}

pub fn path(home: &Path, configured: &str) -> PathBuf {
    home.join(configured)
}

pub fn sample_point(sample: &Sample, previous_requests: u64, now: u64) -> Point {
    let absolute = sample.nginx.map_or(0, |nginx| nginx.requests);
    let requests_delta = if previous_requests == 0 {
        0
    } else {
        absolute.saturating_sub(previous_requests)
    };
    Point {
        at: now,
        cpu_load: sample.load.one,
        memory_used_kib: sample.memory.used_kib(),
        memory_total_kib: sample.memory.total_kib,
        requests_delta,
        nginx_requests: absolute,
    }
}
