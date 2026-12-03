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
    /// Bumped by every mutation, so a caller can persist only what changed.
    /// Not part of the on-disk format: it is bookkeeping, and `WRITTEN` starts
    /// empty, so the first persist after a load writes every component.
    #[serde(skip)]
    revision: u64,
}

impl Accounts {
    /// Monotonic counter used to skip an unchanged store.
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

    pub fn authenticate(&self, username: &str, provided: &str) -> Option<&Account> {
        let normalised = username.trim().to_ascii_lowercase();
        match self.users.get(&normalised) {
            Some(account) if account.can_view() => {
                if password::verify(provided, &account.password_hash) {
                    Some(account)
                } else {
                    None
                }
            }
            Some(_) => None,
            None => {
                password::dummy_verify(provided);
                None
            }
        }
    }

    pub fn register(
        &mut self,
        username: &str,
        password: &str,
        role: Role,
        now: u64,
    ) -> Result<&Account, AccountError> {
        self.revision = self.revision.wrapping_add(1);
        let username = validate_username(username)?;
        validate_password(password, MIN_PASSWORD_LEN)?;
        if self.users.contains_key(&username) {
            return Err(AccountError::UsernameTaken(username));
        }
        let hash = password::hash(password).map_err(|_| AccountError::BadUsername)?;
        self.users.insert(
            username.clone(),
            Account {
                username: username.clone(),
                role,
                password_hash: hash,
                created_at: now,
                disabled: false,
            },
        );
        Ok(self.users.get(&username).expect("just inserted"))
    }

    pub fn remove(&mut self, username: &str) -> Result<bool, AccountError> {
        self.revision = self.revision.wrapping_add(1);
        let normalised = username.trim().to_ascii_lowercase();
        let Some(account) = self.users.get(&normalised) else {
            return Ok(false);
        };
        if account.role == Role::Owner && self.owner_count() <= 1 {
            return Err(AccountError::LastOwner);
        }
        self.users.remove(&normalised);
        Ok(true)
    }

    pub fn set_role(&mut self, username: &str, role: Role) -> Result<(), AccountError> {
        self.revision = self.revision.wrapping_add(1);
        let normalised = username.trim().to_ascii_lowercase();
        let Some(account) = self.users.get(&normalised) else {
            return Ok(());
        };
        if account.role == Role::Owner && role != Role::Owner && self.owner_count() <= 1 {
            return Err(AccountError::LastOwner);
        }
        if let Some(account) = self.users.get_mut(&normalised) {
            account.role = role;
        }
        Ok(())
    }

    /// Disable an account. The last remaining owner cannot be disabled.
    pub fn disable(&mut self, username: &str) -> Result<(), AccountError> {
        self.revision = self.revision.wrapping_add(1);
        let normalised = username.trim().to_ascii_lowercase();
        let Some(account) = self.users.get(&normalised) else {
            return Ok(());
        };
        if account.can_administer_users() && self.active_owner_count() <= 1 {
            return Err(AccountError::LastOwner);
        }
        if let Some(account) = self.users.get_mut(&normalised) {
            account.disabled = true;
        }
        Ok(())
    }

    /// Re-enable a disabled account.
    pub fn enable(&mut self, username: &str) -> Result<(), AccountError> {
        self.revision = self.revision.wrapping_add(1);
        let normalised = username.trim().to_ascii_lowercase();
        let Some(account) = self.users.get_mut(&normalised) else {
            return Ok(());
        };
        account.disabled = false;
        Ok(())
    }

    pub fn set_password(&mut self, username: &str, password: &str) -> Result<(), AccountError> {
        self.revision = self.revision.wrapping_add(1);
        validate_password(password, MIN_PASSWORD_LEN)?;
        let normalised = username.trim().to_ascii_lowercase();
        let hash = password::hash(password).map_err(|_| AccountError::BadUsername)?;
        if let Some(account) = self.users.get_mut(&normalised) {
            account.password_hash = hash;
        }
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
