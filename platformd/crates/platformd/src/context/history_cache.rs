use super::Api;
use crate::views::HistorySummary;
use std::sync::Arc;

impl Api {
    pub(crate) fn history_summary_cached(&self) -> Arc<HistorySummary> {
        if let Ok(history) = self.history.read() {
            return self.history_summary(&history);
        }
        let history = crate::history::History::default();
        Arc::new(crate::views::history_summary(&history))
    }

    pub(crate) fn history_summary(
        &self,
        history: &crate::history::History,
    ) -> Arc<HistorySummary> {
        let revision = history.revision();
        if let Ok(cache) = self.summary_cache.lock() {
            if let Some((cached_revision, derived)) = cache.as_ref() {
                if *cached_revision == revision {
                    return Arc::clone(derived);
                }
            }
        }
        let derived = Arc::new(crate::views::history_summary(history));
        if let Ok(mut cache) = self.summary_cache.lock() {
            *cache = Some((revision, Arc::clone(&derived)));
        }
        derived
    }
}
