use super::Api;

const TRACE_RING: usize = 20;

impl Api {
    pub fn record_trace(&self, trace: crate::trace::Trace) {
        let Ok(mut traces) = self.traces.lock() else {
            return;
        };
        traces.push_front(trace);
        traces.truncate(TRACE_RING);
    }

    pub fn traces(&self) -> Vec<crate::trace::Trace> {
        self.traces
            .lock()
            .map_or_else(|_| Vec::new(), |traces| traces.iter().cloned().collect())
    }

    pub(crate) fn traces_json(&self) -> String {
        let Ok(traces) = self.traces.lock() else {
            return "[]".to_string();
        };
        serde_json::to_string(&*traces).unwrap_or_else(|_| "[]".to_string())
    }
}
