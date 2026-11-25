use std::collections::BTreeMap;

pub const MAX_ATTEMPTS: u32 = 8;
pub const WINDOW_SECS: u64 = 300;
pub const LOCKOUT_SECS: u64 = 300;

#[derive(Debug, Default)]
pub struct LoginLimiter {
    attempts: BTreeMap<String, Track>,
}

#[derive(Debug, Clone, Copy)]
struct Track {
    failures: u32,
    first_failure: u64,
    locked_until: u64,
}

pub enum Verdict {
    Allowed,
    Locked { retry_after_secs: u64 },
}

impl LoginLimiter {
    pub fn check(&mut self, username: &str, now: u64) -> Verdict {
        self.expire(now);
        match self.attempts.get(username) {
            Some(track) if track.locked_until > now => Verdict::Locked {
                retry_after_secs: track.locked_until - now,
            },
            _ => Verdict::Allowed,
        }
    }

    pub fn record_failure(&mut self, username: &str, now: u64) {
        let track = self.attempts.entry(username.to_string()).or_insert(Track {
            failures: 0,
            first_failure: now,
            locked_until: 0,
        });
        if now.saturating_sub(track.first_failure) > WINDOW_SECS {
            track.failures = 0;
            track.first_failure = now;
        }
        track.failures += 1;
        if track.failures >= MAX_ATTEMPTS {
            track.locked_until = now.saturating_add(LOCKOUT_SECS);
            track.failures = 0;
            track.first_failure = now;
        }
    }

    pub fn record_success(&mut self, username: &str) {
        self.attempts.remove(username);
    }

    pub fn expire(&mut self, now: u64) -> usize {
        let before = self.attempts.len();
        self.attempts.retain(|_, track| {
            track.locked_until > now
                || (track.first_failure > 0
                    && now.saturating_sub(track.first_failure) <= WINDOW_SECS)
        });
        before - self.attempts.len()
    }

    pub fn len(&self) -> usize {
        self.attempts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.attempts.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_until_the_threshold() {
        let mut limiter = LoginLimiter::default();
        for tick in 0..MAX_ATTEMPTS - 1 {
            limiter.record_failure("alice", 1000 + u64::from(tick));
        }
        assert!(matches!(limiter.check("alice", 1000), Verdict::Allowed));
    }

    #[test]
    fn locks_after_the_threshold() {
        let mut limiter = LoginLimiter::default();
        for _ in 0..MAX_ATTEMPTS {
            limiter.record_failure("alice", 1000);
        }
        assert!(matches!(
            limiter.check("alice", 1000),
            Verdict::Locked { .. }
        ));
    }

    #[test]
    fn lock_expires() {
        let mut limiter = LoginLimiter::default();
        for _ in 0..MAX_ATTEMPTS {
            limiter.record_failure("alice", 1000);
        }
        assert!(matches!(
            limiter.check("alice", 1000 + LOCKOUT_SECS + 1),
            Verdict::Allowed
        ));
    }

    #[test]
    fn success_clears_failures() {
        let mut limiter = LoginLimiter::default();
        for _ in 0..MAX_ATTEMPTS - 1 {
            limiter.record_failure("alice", 1000);
        }
        limiter.record_success("alice");
        assert!(limiter.is_empty());
    }

    #[test]
    fn failures_outside_the_window_do_not_accumulate() {
        let mut limiter = LoginLimiter::default();
        for round in 0..MAX_ATTEMPTS * 2 {
            limiter.record_failure("alice", 1000 + u64::from(round) * (WINDOW_SECS + 1));
        }
        assert!(matches!(
            limiter.check("alice", 10_000_000),
            Verdict::Allowed
        ));
    }

    #[test]
    fn usernames_are_independent() {
        let mut limiter = LoginLimiter::default();
        for _ in 0..MAX_ATTEMPTS {
            limiter.record_failure("alice", 1000);
        }
        assert!(matches!(limiter.check("bob", 1000), Verdict::Allowed));
    }
}
