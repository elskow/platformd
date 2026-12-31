use std::sync::Mutex;

pub mod account;
pub mod accounts;
pub mod audit;
pub mod csrf;
mod hex;
pub mod limiter;
pub mod password;
mod policy;
mod pool;
pub mod private_file;
pub mod session;

pub use account::{Account, AccountError, Role};
pub use accounts::Accounts;
pub use audit::AuditLog;
pub use csrf::CsrfTokens;
pub use limiter::{LoginLimiter, Verdict};
pub use policy::AuthPolicy;
pub use pool::{hash_password, init_proof_pool};
pub use session::Sessions;

pub const CSRF_TTL_SECS: u64 = 24 * 3600;

pub(crate) struct AuthFiles {
    pub accounts: std::path::PathBuf,
    pub sessions: std::path::PathBuf,
    pub audit: std::path::PathBuf,
}

#[derive(Debug, Default)]
struct Written {
    accounts: Option<u64>,
    sessions: Option<u64>,
    audit: Option<u64>,
}

pub struct AuthState {
    pub accounts: Accounts,
    pub sessions: Sessions,
    pub csrf: CsrfTokens,
    pub limiter: LoginLimiter,
    pub audit: AuditLog,
    pub allow_registration: bool,
    pub session_ttl_secs: u64,
    files: Option<AuthFiles>,
    written: Mutex<Written>,
    persist: Mutex<()>,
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
            .field("files", &self.files.is_some())
            .field("written", &self.written)
            .field("persist", &"<serialiser>")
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
            files: None,
            written: Mutex::new(Written::default()),
            persist: Mutex::new(()),
        }
    }

    pub(crate) fn install_files(&mut self, files: AuthFiles) {
        self.files = Some(files);
    }

    pub fn persist(&self) {
        let Some(files) = self.files.as_ref() else {
            return;
        };
        let Ok(_serial) = self.persist.lock() else {
            eprintln!("platformd: persist serialiser is poisoned; not persisting");
            return;
        };
        let Ok(mut written) = self.written.lock() else {
            eprintln!("platformd: state bookkeeping is poisoned; rewriting all state");
            let _ = self.accounts.store(&files.accounts);
            let _ = self.sessions.store(&files.sessions);
            let _ = self.audit.store(&files.audit);
            return;
        };
        let accounts = self.accounts.revision();
        if written.accounts != Some(accounts) {
            match self.accounts.store(&files.accounts) {
                Ok(()) => written.accounts = Some(accounts),
                Err(e) => eprintln!("platformd: cannot store accounts: {e}"),
            }
        }
        let sessions = self.sessions.revision();
        if written.sessions != Some(sessions) {
            match self.sessions.store(&files.sessions) {
                Ok(()) => written.sessions = Some(sessions),
                Err(e) => eprintln!("platformd: cannot store sessions: {e}"),
            }
        }
        let audit = self.audit.revision();
        if written.audit != Some(audit) {
            match self.audit.store(&files.audit) {
                Ok(()) => written.audit = Some(audit),
                Err(e) => eprintln!("platformd: cannot store audit log: {e}"),
            }
        }
    }

    pub fn login(
        &mut self,
        username: &str,
        provided: &str,
        now: u64,
    ) -> Result<LoginOutcome, ProofUnavailable> {
        self.login_from(username, provided, now, None)
    }

    pub fn login_from(
        &mut self,
        username: &str,
        provided: &str,
        now: u64,
        client: Option<std::net::IpAddr>,
    ) -> Result<LoginOutcome, ProofUnavailable> {
        let attempt = login_prepare(self, username, now, client);
        let proof = match login_check(&attempt, provided) {
            Ok(proof) => proof,
            Err(err) => {
                login_refund(self, &attempt);
                return Err(err);
            }
        };
        Ok(login_finish(self, attempt, proof, now))
    }

    pub fn account_for(&self, session_id: &str, now: u64) -> Option<&Account> {
        let session = self.sessions.lookup(session_id, now)?;
        self.accounts.get(&session.username)
    }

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

    pub fn revoke_user_sessions(&mut self, username: &str) {
        for id in self.sessions.remove_user(username) {
            self.csrf.forget_session(&id);
        }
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
        pair_key: String,
        ip_key: Option<String>,
        user_key: String,
        user: String,
        hash: Option<String>,
    },
}

impl std::fmt::Debug for LoginAttempt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoginAttempt::Locked { retry_after_secs } => f
                .debug_struct("Locked")
                .field("retry_after_secs", retry_after_secs)
                .finish(),
            LoginAttempt::Check {
                pair_key,
                user,
                hash,
                ..
            } => f
                .debug_struct("Check")
                .field("pair_key", pair_key)
                .field("user", user)
                .field("hash", &hash.as_ref().map(|_| "<redacted>"))
                .finish(),
        }
    }
}

/// The outcome of a password check. Unavailability is a separate `Result`
/// error, so `login_finish` can never be handed a proof that never ran.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Proof {
    Verified,
    Rejected,
}

impl Proof {
    pub fn is_verified(self) -> bool {
        matches!(self, Proof::Verified)
    }
}

/// The proof workers could not run (spawn failed, queue full, or worker died).
/// Login handlers answer 503 and refund any tentative limiter reservation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the password proof workers are unavailable")]
pub struct ProofUnavailable;

pub fn login_prepare(
    auth: &mut AuthState,
    username: &str,
    now: u64,
    ip: Option<std::net::IpAddr>,
) -> LoginAttempt {
    let user = username.trim().to_ascii_lowercase();
    let pair_key = match ip {
        Some(ip) => format!("pair|{ip}|{user}"),
        None => format!("pair||{user}"),
    };
    let ip_key = ip.map(|ip| format!("ip|{ip}"));
    let user_key = format!("user|{user}");

    if let Verdict::Locked { retry_after_secs } =
        auth.limiter
            .check_and_reserve(&pair_key, ip_key.as_deref(), &user_key, now)
    {
        return LoginAttempt::Locked { retry_after_secs };
    }
    let hash = auth
        .accounts
        .get(&user)
        .filter(|account| account.can_view())
        .map(|account| account.password_hash.clone());
    LoginAttempt::Check {
        pair_key,
        ip_key,
        user_key,
        user,
        hash,
    }
}

pub fn login_refund(auth: &mut AuthState, attempt: &LoginAttempt) {
    if let LoginAttempt::Check {
        pair_key,
        ip_key,
        user_key,
        ..
    } = attempt
    {
        auth.limiter.refund(pair_key, ip_key.as_deref(), user_key);
    }
}

pub fn login_check(attempt: &LoginAttempt, provided: &str) -> Result<Proof, ProofUnavailable> {
    match attempt {
        LoginAttempt::Locked { .. } => Ok(Proof::Rejected),
        LoginAttempt::Check { hash, .. } => {
            if pool::prove(hash.as_deref(), provided)? {
                Ok(Proof::Verified)
            } else {
                Ok(Proof::Rejected)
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
    let (pair_key, ip_key, user_key, user) = match attempt {
        LoginAttempt::Locked { retry_after_secs } => {
            return LoginOutcome::Locked { retry_after_secs }
        }
        LoginAttempt::Check {
            pair_key,
            ip_key,
            user_key,
            user,
            ..
        } => (pair_key, ip_key, user_key, user),
    };

    let account = auth
        .accounts
        .get(&user)
        .filter(|account| account.can_view());
    if proof.is_verified() {
        if let Some(account) = account {
            let username = account.username.clone();
            auth.limiter
                .clear_pair_on_success(&pair_key, ip_key.as_deref(), &user_key);
            let id = auth.sessions.create(&username, now, auth.session_ttl_secs);
            auth.audit.record(&username, "signed in", None, None, now);
            return LoginOutcome::Session(id);
        }
    }
    // Attempt was already tentatively charged during `login_prepare`.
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

pub fn parse_cookie_value<'a>(header: Option<&'a str>, name: &str) -> Option<&'a str> {
    let header = header?;
    header.split(';').find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        (key.trim() == name)
            .then(|| value.trim())
            .filter(|value| !value.is_empty())
    })
}

pub fn parse_cookie(header: Option<&str>, name: &str) -> Option<String> {
    parse_cookie_value(header, name).map(str::to_owned)
}
