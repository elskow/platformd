use platformd::history::{History, Point, SAMPLE_CAPACITY};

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
