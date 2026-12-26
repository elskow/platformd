use crate::auth::account::{validate_password, validate_username, Account, AccountError, Role};
use crate::auth::password;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const MIN_PASSWORD_LEN: usize = 10;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Accounts {
    #[serde(default)]
    users: BTreeMap<String, Account>,

    #[serde(skip)]
    revision: u64,
}

impl Accounts {
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn load(path: &Path) -> Result<Self, AccountStoreError> {
        let raw = match std::fs::read_to_string(path) {
            Ok(raw) => raw,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Accounts::default()),
            Err(source) => {
                return Err(AccountStoreError::Io {
                    path: path.into(),
                    source,
                })
            }
        };
        let parsed: Accounts =
            serde_json::from_str(&raw).map_err(|source| AccountStoreError::Json {
                path: path.into(),
                source,
            })?;
        Ok(parsed)
    }

    pub fn store(&self, path: &Path) -> Result<(), AccountStoreError> {
        let raw = serde_json::to_string_pretty(self).map_err(|source| AccountStoreError::Json {
            path: path.into(),
            source,
        })?;
        crate::auth::private_file::write_private(path, &raw).map_err(|source| {
            AccountStoreError::Io {
                path: path.into(),
                source,
            }
        })
    }

    pub fn is_empty(&self) -> bool {
        self.users.is_empty()
    }

    pub fn len(&self) -> usize {
        self.users.len()
    }

    pub fn get(&self, username: &str) -> Option<&Account> {
        self.users.get(username)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Account> {
        self.users.values()
    }

    pub fn register(
        &mut self,
        username: &str,
        password: &str,
        role: Role,
        now: u64,
    ) -> Result<&Account, AccountError> {
        let username = validate_username(username)?;
        validate_password(password, MIN_PASSWORD_LEN)?;
        if self.users.contains_key(&username) {
            return Err(AccountError::UsernameTaken(username));
        }
        let hash = password::hash(password).map_err(|_| AccountError::HashFailed)?;
        self.register_hashed(&username, hash, role, now)
    }

    pub fn register_hashed(
        &mut self,
        username: &str,
        password_hash: String,
        role: Role,
        now: u64,
    ) -> Result<&Account, AccountError> {
        let username = validate_username(username)?;
        if self.users.contains_key(&username) {
            return Err(AccountError::UsernameTaken(username));
        }
        self.users.insert(
            username.clone(),
            Account {
                username: username.clone(),
                role,
                password_hash,
                created_at: now,
                disabled: false,
            },
        );
        self.revision = self.revision.wrapping_add(1);
        Ok(self.users.get(&username).expect("just inserted"))
    }

    pub fn remove(&mut self, username: &str) -> Result<bool, AccountError> {
        let normalised = username.trim().to_ascii_lowercase();
        let Some(account) = self.users.get(&normalised) else {
            return Err(AccountError::NotFound(normalised));
        };
        if account.can_administer_users() && self.active_owner_count() <= 1 {
            return Err(AccountError::LastOwner);
        }
        self.users.remove(&normalised);
        self.revision = self.revision.wrapping_add(1);
        Ok(true)
    }

    pub fn set_role(&mut self, username: &str, role: Role) -> Result<(), AccountError> {
        let normalised = username.trim().to_ascii_lowercase();
        let Some(account) = self.users.get(&normalised) else {
            return Err(AccountError::NotFound(normalised));
        };
        if account.can_administer_users() && role != Role::Owner && self.active_owner_count() <= 1 {
            return Err(AccountError::LastOwner);
        }
        if let Some(account) = self.users.get_mut(&normalised) {
            account.role = role;
        }
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    pub fn disable(&mut self, username: &str) -> Result<(), AccountError> {
        let normalised = username.trim().to_ascii_lowercase();
        let Some(account) = self.users.get(&normalised) else {
            return Err(AccountError::NotFound(normalised));
        };
        if account.can_administer_users() && self.active_owner_count() <= 1 {
            return Err(AccountError::LastOwner);
        }
        if let Some(account) = self.users.get_mut(&normalised) {
            account.disabled = true;
        }
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    pub fn enable(&mut self, username: &str) -> Result<(), AccountError> {
        let normalised = username.trim().to_ascii_lowercase();
        let Some(account) = self.users.get_mut(&normalised) else {
            return Err(AccountError::NotFound(normalised));
        };
        account.disabled = false;
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    pub fn set_password(&mut self, username: &str, password: &str) -> Result<(), AccountError> {
        validate_password(password, MIN_PASSWORD_LEN)?;
        let normalised = username.trim().to_ascii_lowercase();
        if !self.users.contains_key(&normalised) {
            return Err(AccountError::NotFound(normalised));
        }
        let hash = password::hash(password).map_err(|_| AccountError::HashFailed)?;
        self.set_password_hashed(&normalised, hash)
    }

    pub fn set_password_hashed(
        &mut self,
        username: &str,
        password_hash: String,
    ) -> Result<(), AccountError> {
        let normalised = username.trim().to_ascii_lowercase();
        let Some(account) = self.users.get_mut(&normalised) else {
            return Err(AccountError::NotFound(normalised));
        };
        account.password_hash = password_hash;
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }

    pub fn owner_count(&self) -> usize {
        self.users
            .values()
            .filter(|account| account.role == Role::Owner)
            .count()
    }

    pub fn active_owner_count(&self) -> usize {
        self.users
            .values()
            .filter(|account| account.role == Role::Owner && !account.disabled)
            .count()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum AccountStoreError {
    #[error("{}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("{}: {source}", path.display())]
    Json {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
}
