use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Viewer,
    Operator,
    Owner,
}

impl Role {
    pub const ALL: [Role; 3] = [Role::Viewer, Role::Operator, Role::Owner];

    pub fn as_str(self) -> &'static str {
        match self {
            Role::Viewer => "viewer",
            Role::Operator => "operator",
            Role::Owner => "owner",
        }
    }

    pub fn can_view(self) -> bool {
        true
    }

    pub fn can_operate(self) -> bool {
        matches!(self, Role::Operator | Role::Owner)
    }

    pub fn can_administer_users(self) -> bool {
        matches!(self, Role::Owner)
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Role {
    type Err = RoleError;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "viewer" => Ok(Role::Viewer),
            "operator" => Ok(Role::Operator),
            "owner" => Ok(Role::Owner),
            other => Err(RoleError(other.to_string())),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown role {0:?}, expected viewer, operator or owner")]
pub struct RoleError(pub String);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AccountError {
    #[error("username must be 3-32 characters of a-z, 0-9, dot, dash or underscore")]
    BadUsername,
    #[error("password must be at least {0} characters")]
    PasswordTooShort(usize),
    #[error("password must be at most 256 characters")]
    PasswordTooLong,
    #[error("username {0:?} is already taken")]
    UsernameTaken(String),
    #[error("user {0:?} was not found")]
    NotFound(String),
    #[error("could not hash password")]
    HashFailed,
    #[error("the last owner cannot be removed or demoted")]
    LastOwner,
}

pub fn validate_username(raw: &str) -> Result<String, AccountError> {
    let normalised = raw.trim().to_ascii_lowercase();
    let bytes = normalised.as_bytes();
    let shape_ok = (3..=32).contains(&bytes.len())
        && bytes.iter().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'.' | b'-' | b'_')
        });
    let starts_ok = bytes
        .first()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    if shape_ok && starts_ok {
        Ok(normalised)
    } else {
        Err(AccountError::BadUsername)
    }
}

pub fn validate_password(raw: &str, minimum: usize) -> Result<(), AccountError> {
    if raw.chars().count() < minimum {
        return Err(AccountError::PasswordTooShort(minimum));
    }
    if raw.chars().count() > 256 {
        return Err(AccountError::PasswordTooLong);
    }
    Ok(())
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Account {
    pub username: String,
    pub role: Role,
    pub password_hash: String,
    pub created_at: u64,
    #[serde(default)]
    pub disabled: bool,
}

impl std::fmt::Debug for Account {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Account")
            .field("username", &self.username)
            .field("role", &self.role)
            .field("password_hash", &"<redacted>")
            .field("created_at", &self.created_at)
            .field("disabled", &self.disabled)
            .finish()
    }
}

impl Account {
    pub fn can_view(&self) -> bool {
        !self.disabled && self.role.can_view()
    }

    pub fn can_operate(&self) -> bool {
        !self.disabled && self.role.can_operate()
    }

    pub fn can_administer_users(&self) -> bool {
        !self.disabled && self.role.can_administer_users()
    }
}
