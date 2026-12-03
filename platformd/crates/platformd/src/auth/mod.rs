pub mod account;
pub mod accounts;
pub mod audit;
pub mod csrf;
mod hex;
pub mod limiter;
pub mod password;
pub mod private_file;
pub mod session;

pub use account::{Account, AccountError, Role};
pub use accounts::Accounts;
pub use audit::AuditLog;
pub use csrf::CsrfTokens;
pub use limiter::{LoginLimiter, Verdict};
pub use session::Sessions;

pub const CSRF_TTL_SECS: u64 = 24 * 3600;

pub struct AuthState {
    pub accounts: Accounts,
    pub sessions: Sessions,
    pub csrf: CsrfTokens,
    pub limiter: LoginLimiter,
    pub audit: AuditLog,
    pub allow_registration: bool,
    pub session_ttl_secs: u64,
}

impl std::fmt::Debug for AuthState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthState")
            .field("accounts", &self.accounts)
            .field("sessions", &self.sessions)
            .field("csrf", &"<redacted>")
            .field("limiter", &self.limiter)
            .field("audit", &self.audit)
            .field("allow_registration", &self.allow_registration)
            .field("session_ttl_secs", &self.session_ttl_secs)
            .finish()
    }
}

impl AuthState {
    pub fn new(accounts: Accounts, sessions: Sessions) -> Self {
        AuthState {
            accounts,
            sessions,
            csrf: CsrfTokens::default(),
            limiter: LoginLimiter::default(),
            audit: AuditLog::default(),
            allow_registration: false,
            session_ttl_secs: 7 * 24 * 3600,
        }
    }

    pub fn login(&mut self, username: &str, provided: &str, now: u64) -> LoginOutcome {
        self.login_from(username, provided, now, None)
    }

    pub fn login_from(
        &mut self,
        username: &str,
        provided: &str,
        now: u64,
        client: Option<std::net::IpAddr>,
    ) -> LoginOutcome {
        let attempt = login_prepare(self, username, now, client);
        let proof = login_check(&attempt, provided);
        login_finish(self, attempt, proof, now)
    }

    pub fn account_for(&self, session_id: &str, now: u64) -> Option<&Account> {
        let session = self.sessions.lookup(session_id, now)?;
        self.accounts.get(&session.username)
    }

    /// End a session: remove it, drop its CSRF token, and audit the sign-out.
    ///
    /// One method on purpose: calling `forget_session` and then this reversed the
    /// order and audited the sign-out as a session expiry.
    pub fn logout(&mut self, session_id: &str, now: u64) -> bool {
        let Some(session) = self.sessions.lookup(session_id, now).cloned() else {
            return false;
        };
        self.sessions.remove(session_id);
        self.csrf.forget_session(session_id);
        self.audit
            .record(&session.username, "signed out", None, None, now);
        true
    }

    /// The session's current CSRF token, without minting one.
    ///
    /// A read path (every request) must not take the write lock, so the token is
    /// Whether the session already holds a token, without minting one.
    pub fn has_csrf_token(&self, session_id: &str, now: u64) -> bool {
        self.csrf.current(session_id, CSRF_TTL_SECS, now).is_some()
    }

    pub fn csrf_for(&self, session_id: &str, now: u64) -> Option<String> {
        self.csrf.current(session_id, CSRF_TTL_SECS, now)
    }

    pub fn issue_csrf(&mut self, session_id: &str, now: u64) -> String {
        self.csrf.issue(session_id, now, CSRF_TTL_SECS)
    }

    pub fn housekeeping(&mut self, now: u64) -> Housekeeping {
        let sessions = self.sessions.prune(now);
        let csrf = self.csrf.prune(CSRF_TTL_SECS, now);
        let attempts = self.limiter.expire(now);
        Housekeeping {
            sessions,
            csrf,
            attempts,
        }
    }

    pub fn csrf_valid(&self, token: &str, session_id: &str, now: u64) -> bool {
        self.csrf.is_valid(token, session_id, CSRF_TTL_SECS, now)
    }

    pub fn bootstrap_owner(
        &mut self,
        username: &str,
        password: &str,
        now: u64,
    ) -> Result<(), String> {
        self.accounts
            .register(username, password, Role::Owner, now)
            .map(|account| {
                let name = account.username.clone();
                self.audit
                    .record(&name, "created the first owner", Some(&name), None, now);
            })
            .map_err(|e| e.to_string())
    }
}

pub enum LoginAttempt {
    Locked {
        retry_after_secs: u64,
    },
    Check {
        key: String,
        user: String,
        hash: Option<String>,
    },
}

impl std::fmt::Debug for LoginAttempt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The Check arm carries a password verifier; never format it.
        match self {
            LoginAttempt::Locked { retry_after_secs } => f
                .debug_struct("Locked")
                .field("retry_after_secs", retry_after_secs)
                .finish(),
            LoginAttempt::Check { key, user, hash } => f
                .debug_struct("Check")
                .field("key", key)
                .field("user", user)
                .field("hash", &hash.as_ref().map(|_| "<redacted>"))
                .finish(),
        }
    }
}

/// Proof that a password was verified against the hash carried by a [`LoginAttempt`].
///
/// Only [`login_check`] can build one: `Proof` holds a private token, so no call
/// site can assert a verification it did not perform.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Proof(Option<Verified>);

/// Unconstructible outside this module: the field is private and there is no `new`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Verified;

impl Proof {
    /// The only way to assert a successful verification, private to `login_check`.
    const VERIFIED: Proof = Proof(Some(Verified));
    /// A failed (or never attempted) verification.
    pub const REJECTED: Proof = Proof(None);

    /// Whether the password matched the stored hash.
    pub fn is_verified(self) -> bool {
        self.0.is_some()
    }
}

pub fn login_prepare(
    auth: &mut AuthState,
    username: &str,
    now: u64,
    ip: Option<std::net::IpAddr>,
) -> LoginAttempt {
    let user = username.trim().to_ascii_lowercase();
    // Both the limiter key and the `Check` payload need the name: without an IP
    // the key is the name itself, and `user` stays live for the attempt.
    let key = match ip {
        Some(ip) => format!("{ip}|{user}"),
        None => user.clone(),
    };
    if let Verdict::Locked { retry_after_secs } = auth.limiter.check(&key, now) {
        return LoginAttempt::Locked { retry_after_secs };
    }
    let hash = auth
        .accounts
        .get(&user)
        .filter(|account| account.can_view())
        .map(|account| account.password_hash.clone());
    LoginAttempt::Check { key, user, hash }
}

/// Password proofs run on a fixed pool of threads.
///
/// One Argon2id run holds ~19 MiB, and glibc keeps a freed arena per thread
/// that touched it: verifying on the request threads would retain a buffer
/// per connection, not per core. The pool bounds compute and memory together.
struct ProofJob {
    hash: Option<String>,
    provided: String,
    reply: std::sync::mpsc::SyncSender<bool>,
}

struct ProofPool {
    workers: Vec<std::sync::mpsc::SyncSender<ProofJob>>,
    next: std::sync::atomic::AtomicUsize,
}

static PROOF_POOL: std::sync::LazyLock<ProofPool> = std::sync::LazyLock::new(|| {
    let mut workers = Vec::new();
    for index in 0..proof_limit() {
        let (tx, rx) = std::sync::mpsc::sync_channel::<ProofJob>(8);
        std::thread::Builder::new()
            .name(format!("proof-{index}"))
            .spawn(move || {
                while let Ok(job) = rx.recv() {
                    let ok = if let Some(hash) = job.hash {
                        password::verify(&job.provided, &hash)
                    } else {
                        password::dummy_verify(&job.provided);
                        false
                    };
                    let _ = job.reply.send(ok);
                }
            })
            .expect("spawn the password proof worker");
        workers.push(tx);
    }
    ProofPool {
        workers,
        next: std::sync::atomic::AtomicUsize::new(0),
    }
});

fn proof_limit() -> usize {
    std::thread::available_parallelism()
        .map_or(1, std::num::NonZeroUsize::get)
        .clamp(1, 4)
}

fn prove(hash: Option<&str>, provided: &str) -> bool {
    let pool = &*PROOF_POOL;
    let index = pool
        .next
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        % pool.workers.len();
    let (reply, wait) = std::sync::mpsc::sync_channel(0);
    let job = ProofJob {
        hash: hash.map(str::to_owned),
        provided: provided.to_owned(),
        reply,
    };
    if pool.workers[index].send(job).is_err() {
        return false;
    }
    wait.recv().unwrap_or(false)
}

pub fn login_check(attempt: &LoginAttempt, provided: &str) -> Proof {
    match attempt {
        LoginAttempt::Locked { .. } => Proof::REJECTED,
        LoginAttempt::Check { hash, .. } => {
            if prove(hash.as_deref(), provided) {
                Proof::VERIFIED
            } else {
                Proof::REJECTED
            }
        }
    }
}

pub fn login_finish(
    auth: &mut AuthState,
    attempt: LoginAttempt,
    proof: Proof,
    now: u64,
) -> LoginOutcome {
    let (key, user) = match attempt {
        LoginAttempt::Locked { retry_after_secs } => {
            return LoginOutcome::Locked { retry_after_secs }
        }
        LoginAttempt::Check { key, user, .. } => (key, user),
    };
    // Re-check against current state: the account may have been disabled or deleted
    // during the ~50ms password verification, which runs outside the lock.
    let account = auth
        .accounts
        .get(&user)
        .filter(|account| account.can_view());
    if proof.is_verified() {
        if let Some(account) = account {
            let username = account.username.clone();
            auth.limiter.record_success(&key);
            let id = auth.sessions.create(&username, now, auth.session_ttl_secs);
            auth.audit.record(&username, "signed in", None, None, now);
            return LoginOutcome::Session(id);
        }
    }
    auth.limiter.record_failure(&key, now);
    auth.audit.record(&user, "failed sign-in", None, None, now);
    LoginOutcome::Rejected
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Housekeeping {
    pub sessions: usize,
    pub csrf: usize,
    pub attempts: usize,
}

impl Housekeeping {
    pub fn changed(&self) -> bool {
        self.sessions + self.csrf + self.attempts > 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoginOutcome {
    Session(String),
    Rejected,
    Locked { retry_after_secs: u64 },
}

pub fn parse_cookie(header: Option<&str>, name: &str) -> Option<String> {
    let header = header?;
    header.split(';').find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        (key.trim() == name && !value.trim().is_empty()).then(|| value.trim().to_string())
    })
}
