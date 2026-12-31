use rand::Rng;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct CsrfTokens {
    issued: BTreeMap<String, Issued>,
    by_session: BTreeMap<String, String>,
}

#[derive(Debug, Clone)]
struct Issued {
    session: String,
    issued_at: u64,
}

impl std::fmt::Debug for CsrfTokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CsrfTokens")
            .field("issued", &self.issued.len())
            .field("by_session", &self.by_session.len())
            .finish()
    }
}

impl CsrfTokens {
    pub fn issue(&mut self, session_id: &str, now: u64, ttl_secs: u64) -> String {
        if let Some(current) = self.by_session.get(session_id).cloned() {
            if self
                .issued
                .get(&current)
                .is_some_and(|issued| issued.issued_at.saturating_add(ttl_secs) > now)
            {
                return current;
            }
            self.issued.remove(&current);
        }

        let token = random_token();
        self.issued.insert(
            token.clone(),
            Issued {
                session: session_id.to_string(),
                issued_at: now,
            },
        );
        self.by_session
            .insert(session_id.to_string(), token.clone());
        token
    }

    pub fn current(&self, session_id: &str, ttl_secs: u64, now: u64) -> Option<String> {
        self.current_str(session_id, ttl_secs, now)
            .map(str::to_owned)
    }

    pub fn current_str(&self, session_id: &str, ttl_secs: u64, now: u64) -> Option<&str> {
        let current = self.by_session.get(session_id)?;
        let issued = self.issued.get(current)?;
        (issued.issued_at.saturating_add(ttl_secs) > now).then_some(current.as_str())
    }

    pub fn is_valid(&self, token: &str, session_id: &str, ttl_secs: u64, now: u64) -> bool {
        self.issued.get(token).is_some_and(|issued| {
            issued.session == session_id && issued.issued_at.saturating_add(ttl_secs) > now
        })
    }

    pub fn forget_session(&mut self, session_id: &str) {
        if let Some(token) = self.by_session.remove(session_id) {
            self.issued.remove(&token);
        }
    }

    pub fn prune(&mut self, ttl_secs: u64, now: u64) -> usize {
        let before = self.issued.len();
        self.issued
            .retain(|_, issued| issued.issued_at.saturating_add(ttl_secs) > now);
        self.by_session
            .retain(|_, token| self.issued.contains_key(token));
        before - self.issued.len()
    }

    pub fn len(&self) -> usize {
        self.issued.len()
    }

    pub fn is_empty(&self) -> bool {
        self.issued.is_empty()
    }
}

fn random_token() -> String {
    let mut bytes = [0u8; 24];
    rand::rng().fill_bytes(&mut bytes);
    super::hex::encode(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_token_per_session() {
        let mut store = CsrfTokens::default();
        let first = store.issue("session-a", 100, 3600);
        let second = store.issue("session-a", 100, 3600);
        assert_eq!(first, second, "the token must be reused, not re-minted");
        assert_eq!(store.len(), 1);
    }

    #[test]
    fn many_requests_do_not_grow_the_store() {
        let mut store = CsrfTokens::default();
        for tick in 0..10_000 {
            store.issue("session-a", 100 + tick % 100, 3600);
        }
        assert_eq!(store.len(), 1, "10k renders must not keep 10k tokens");
    }

    #[test]
    fn a_token_only_validates_for_its_own_session() {
        let mut store = CsrfTokens::default();
        let token = store.issue("session-a", 100, 3600);
        assert!(store.is_valid(&token, "session-a", 3600, 100));
        assert!(!store.is_valid(&token, "session-b", 3600, 100));
    }

    #[test]
    fn tokens_expire_and_can_be_reissued() {
        let mut store = CsrfTokens::default();
        let stale = store.issue("session-a", 100, 3600);
        assert!(!store.is_valid(&stale, "session-a", 3600, 20_000));
        let fresh = store.issue("session-a", 20_000, 3600);
        assert_ne!(stale, fresh);
        assert!(store.is_valid(&fresh, "session-a", 3600, 20_000));
        assert_eq!(store.len(), 1, "the stale token is dropped");
    }

    #[test]
    fn pruning_drops_expired_tokens() {
        let mut store = CsrfTokens::default();
        store.issue("session-a", 100, 3600);
        store.issue("session-b", 9000, 3600);
        assert_eq!(store.prune(3600, 10_000), 1);
        assert_eq!(store.len(), 1);
    }

    #[test]
    fn forgetting_a_session_removes_its_token() {
        let mut store = CsrfTokens::default();
        let token = store.issue("session-a", 100, 3600);
        store.forget_session("session-a");
        assert_eq!(store.len(), 0);
        assert!(!store.is_valid(&token, "session-a", 3600, 100));
    }
}
