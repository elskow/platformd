use std::time::Instant;

#[derive(Debug, Clone, serde::Serialize)]
pub struct Step {
    pub name: String,
    pub ms: u64,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Trace {
    pub op: String,
    pub started_at: u64,
    pub total_ms: u64,
    pub ok: bool,
    pub steps: Vec<Step>,
    #[serde(skip)]
    started: Option<Instant>,
}

impl Trace {
    pub fn begin(op: impl Into<String>, now: u64) -> Self {
        Trace {
            op: op.into(),
            started_at: now,
            total_ms: 0,
            ok: true,
            steps: Vec::new(),
            started: Some(Instant::now()),
        }
    }

    pub fn step<T>(&mut self, name: impl Into<String>, f: impl FnOnce() -> T) -> T {
        let at = Instant::now();
        let out = f();
        self.steps.push(Step {
            name: name.into(),
            ms: elapsed_ms(at),
        });
        out
    }

    #[must_use]
    pub fn finish(mut self) -> Self {
        self.total_ms = self.elapsed();
        self.ok = true;
        self
    }

    #[must_use]
    pub fn finish_failed(mut self) -> Self {
        self.total_ms = self.elapsed();
        self.ok = false;
        self
    }

    fn elapsed(&mut self) -> u64 {
        let total = self.started.map_or(0, elapsed_ms);
        self.started = None;
        total
    }
}

fn elapsed_ms(since: Instant) -> u64 {
    u64::try_from(since.elapsed().as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_records_its_time_and_preserves_the_value() {
        let mut trace = Trace::begin("probe", 1);
        let value = trace.step("work", || 41 + 1);
        assert_eq!(value, 42, "the closure's value is untouched");
        assert_eq!(trace.steps.len(), 1);
        assert_eq!(trace.steps[0].name, "work");
    }

    #[test]
    fn a_finishing_trace_carries_the_outcome() {
        assert!(Trace::begin("probe", 1).finish().ok);
        assert!(!Trace::begin("probe", 1).finish_failed().ok);
    }
}
