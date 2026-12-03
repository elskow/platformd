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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

    pub fn is_empty(&self) -> bool {
        self.attempts.is_empty()
    }
}
