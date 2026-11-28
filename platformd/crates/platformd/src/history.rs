use platform_runtime::metrics::Sample;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

pub const SAMPLE_CAPACITY: usize = 180;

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
        (self.memory_used_kib as f32 / self.memory_total_kib as f32) * 100.0
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct History {
    points: VecDeque<Point>,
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
            let point = Point {
                at: fields[0].parse().unwrap_or(0),
                cpu_load: fields[1].parse().unwrap_or(0.0),
                memory_used_kib: fields[2].parse().unwrap_or(0),
                memory_total_kib: fields[3].parse().unwrap_or(0),
                requests_delta: fields[4].parse().unwrap_or(0),
                nginx_requests: fields.get(5).and_then(|v| v.parse().ok()).unwrap_or(0),
            };
            points.push_back(point);
        }
        while points.len() > SAMPLE_CAPACITY {
            points.pop_front();
        }
        History { points }
    }

    pub fn record(&mut self, point: Point) {
        self.points.push_back(point);
        while self.points.len() > SAMPLE_CAPACITY {
            self.points.pop_front();
        }
    }

    pub fn store(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let body = self
            .points
            .iter()
            .map(|p| {
                format!(
                    "{} {:.2} {} {} {} {}\n",
                    p.at,
                    p.cpu_load,
                    p.memory_used_kib,
                    p.memory_total_kib,
                    p.requests_delta,
                    p.nginx_requests
                )
            })
            .collect::<String>();
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, body)?;
        std::fs::rename(tmp, path)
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
        let points = self
            .points
            .iter()
            .rev()
            .take(width)
            .rev()
            .collect::<Vec<_>>();
        if points.is_empty() {
            return String::new();
        }
        let max = points
            .iter()
            .map(|p| value(**p))
            .fold(0.0f32, f32::max)
            .max(1.0);
        points
            .iter()
            .map(|point| {
                let ratio = (value(**point) / max).clamp(0.0, 1.0);
                let index = ((ratio * 7.0).round() as usize).min(7);
                const BLOCKS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
                BLOCKS[index]
            })
            .collect()
    }
}

pub fn path(home: &Path, configured: &str) -> PathBuf {
    home.join(configured)
}

pub fn sample_point(sample: &Sample, previous_requests: u64, now: u64) -> Point {
    let absolute = sample.nginx.map(|nginx| nginx.requests).unwrap_or(0);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn point(at: u64, cpu: f32, used: u64, total: u64, reqs: u64) -> Point {
        Point {
            at,
            cpu_load: cpu,
            memory_used_kib: used,
            memory_total_kib: total,
            requests_delta: reqs,
            nginx_requests: 0,
        }
    }

    #[test]
    fn round_trips_through_a_file() {
        let dir = std::env::temp_dir().join(format!("platform-history-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("history.tbl");
        let mut history = History::default();
        history.record(point(100, 0.5, 1000, 4000, 3));
        history.record(point(130, 0.7, 1200, 4000, 9));
        history.store(&path).unwrap();
        let loaded = History::load(&path);
        assert_eq!(loaded.points().len(), 2);
        assert_eq!(loaded.latest().unwrap().requests_delta, 9);
    }

    #[test]
    fn caps_at_capacity() {
        let mut history = History::default();
        for tick in 0..500 {
            history.record(point(tick, 0.1, 100, 1000, 0));
        }
        assert_eq!(history.points().len(), SAMPLE_CAPACITY);
        assert_eq!(history.latest().unwrap().at, 499);
    }

    #[test]
    fn spark_scales_to_the_window_maximum() {
        let mut history = History::default();
        history.record(point(1, 0.0, 100, 1000, 0));
        history.record(point(2, 4.0, 100, 1000, 0));
        let spark = history.spark(|p| p.cpu_load, 60);
        assert_eq!(spark.chars().count(), 2);
        assert!(spark.starts_with('▁'));
        assert!(spark.ends_with('█'));
    }

    #[test]
    fn memory_percent_is_guarded_against_zero_total() {
        assert_eq!(point(0, 0.0, 10, 0, 0).memory_percent(), 0.0);
        assert_eq!(point(0, 0.0, 500, 1000, 0).memory_percent(), 50.0);
    }
}
