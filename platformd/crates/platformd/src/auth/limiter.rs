use std::collections::BTreeMap;

pub const MAX_ATTEMPTS: u32 = 8;
pub const MAX_IP_ATTEMPTS: u32 = 32;
pub const MAX_USER_ATTEMPTS: u32 = 24;
pub const WINDOW_SECS: u64 = 300;
pub const LOCKOUT_SECS: u64 = 300;
const MAX_ENTRIES: usize = 4096;
const EXPIRE_INTERVAL_SECS: u64 = 30;

#[derive(Debug, Default)]
pub struct LoginLimiter {
    attempts: BTreeMap<String, Track>,
    last_expire: u64,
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
    pub fn check(&mut self, key: &str, now: u64) -> Verdict {
        self.maybe_expire(now);
        self.check_key(key, now)
    }

    pub fn check_and_reserve(
        &mut self,
        pair_key: &str,
        ip_key: Option<&str>,
        user_key: &str,
        now: u64,
    ) -> Verdict {
        self.maybe_expire(now);
        for key in [Some(pair_key), ip_key, Some(user_key)]
            .into_iter()
            .flatten()
        {
            if let Verdict::Locked { retry_after_secs } = self.check_key(key, now) {
                return Verdict::Locked { retry_after_secs };
            }
        }
        // Tentatively charge attempts before releasing the lock to stop parallel bursts.
        self.bump(pair_key, MAX_ATTEMPTS, now);
        if let Some(ip_key) = ip_key {
            self.bump(ip_key, MAX_IP_ATTEMPTS, now);
        }
        self.bump(user_key, MAX_USER_ATTEMPTS, now);
        Verdict::Allowed
    }

    pub fn refund(&mut self, pair_key: &str, ip_key: Option<&str>, user_key: &str) {
        for key in [Some(pair_key), ip_key, Some(user_key)]
            .into_iter()
            .flatten()
        {
            if let Some(track) = self.attempts.get_mut(key) {
                track.failures = track.failures.saturating_sub(1);
                if track.failures == 0 && track.locked_until == 0 {
                    self.attempts.remove(key);
                }
            }
        }
    }

    pub fn record_failure(&mut self, key: &str, now: u64) {
        self.maybe_expire(now);
        self.bump(key, MAX_ATTEMPTS, now);
    }

    pub fn record_success(&mut self, key: &str) {
        self.attempts.remove(key);
    }

    pub fn clear_pair_on_success(&mut self, pair_key: &str, ip_key: Option<&str>, user_key: &str) {
        self.attempts.remove(pair_key);
        if let Some(ip_key) = ip_key {
            if let Some(track) = self.attempts.get_mut(ip_key) {
                track.failures = track.failures.saturating_sub(1);
                if track.failures == 0 && track.locked_until == 0 {
                    self.attempts.remove(ip_key);
                }
            }
        }
        if let Some(track) = self.attempts.get_mut(user_key) {
            track.failures = track.failures.saturating_sub(1);
            if track.failures == 0 && track.locked_until == 0 {
                self.attempts.remove(user_key);
            }
        }
    }

    pub fn expire(&mut self, now: u64) -> usize {
        self.last_expire = now;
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

    fn check_key(&self, key: &str, now: u64) -> Verdict {
        match self.attempts.get(key) {
            Some(track) if track.locked_until > now => Verdict::Locked {
                retry_after_secs: track.locked_until - now,
            },
            _ => Verdict::Allowed,
        }
    }

    fn maybe_expire(&mut self, now: u64) {
        if self.attempts.len() >= MAX_ENTRIES
            || now.saturating_sub(self.last_expire) >= EXPIRE_INTERVAL_SECS
        {
            self.expire(now);
        }
    }

    fn bump(&mut self, key: &str, threshold: u32, now: u64) {
        if !self.attempts.contains_key(key) && self.attempts.len() >= MAX_ENTRIES {
            // Evict the oldest unlocked entry (or oldest overall) when capped.
            let victim = self
                .attempts
                .iter()
                .min_by_key(|(_, t)| (t.locked_until > now, t.first_failure))
                .map(|(k, _)| k.clone());
            if let Some(victim) = victim {
                self.attempts.remove(&victim);
            }
        }
        let track = self.attempts.entry(key.to_string()).or_insert(Track {
            failures: 0,
            first_failure: now,
            locked_until: 0,
        });
        if now.saturating_sub(track.first_failure) > WINDOW_SECS {
            track.failures = 0;
            track.first_failure = now;
        }
        track.failures += 1;
        if track.failures >= threshold {
            track.locked_until = now.saturating_add(LOCKOUT_SECS);
            track.failures = 0;
            track.first_failure = now;
        }
    }
}
