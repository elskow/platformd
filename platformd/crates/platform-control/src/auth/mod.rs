pub mod account;
pub mod accounts;
pub mod audit;
pub mod csrf;
pub mod limiter;
pub mod password;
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
        let user = username.trim().to_ascii_lowercase();
        let limit_key = match client {
            Some(ip) => format!("{ip}|{user}"),
            None => user.clone(),
        };
        if let Verdict::Locked { retry_after_secs } = self.limiter.check(&limit_key, now) {
            return LoginOutcome::Locked { retry_after_secs };
        }
        match self.accounts.authenticate(&user, provided) {
            Some(account) => {
                let username = account.username.clone();
                self.limiter.record_success(&limit_key);
                let id = self.sessions.create(&username, now, self.session_ttl_secs);
                self.audit.record(&username, "signed in", None, None, now);
                LoginOutcome::Session(id)
            }
            None => {
                self.limiter.record_failure(&limit_key, now);
                self.audit.record(&user, "failed sign-in", None, None, now);
                LoginOutcome::Rejected
            }
        }
    }

    pub fn account_for(&self, session_id: &str, now: u64) -> Option<&Account> {
        let session = self.sessions.lookup(session_id, now)?;
        self.accounts.get(&session.username)
    }

    pub fn logout(&mut self, session_id: &str, now: u64) {
        if let Some(session) = self.sessions.lookup(session_id, now).cloned() {
            self.sessions.remove(session_id);
            self.audit
                .record(&session.username, "signed out", None, None, now);
        }
    }

    pub fn issue_csrf(&mut self, session_id: &str, now: u64) -> String {
        self.csrf.issue(session_id, now, CSRF_TTL_SECS)
    }

    pub fn forget_session(&mut self, session_id: &str, now: u64) {
        if let Some(session) = self.sessions.lookup(session_id, now) {
            let username = session.username.clone();
            self.sessions.remove(session_id);
            self.csrf.forget_session(session_id);
            self.audit
                .record(&username, "session expired", None, None, now);
        }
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
