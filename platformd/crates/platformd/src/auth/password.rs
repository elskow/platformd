use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use argon2::Argon2;
use password_hash::phc::PasswordHash;

pub fn hash(password: &str) -> Result<String, String> {
    Argon2::default()
        .hash_password(password.as_bytes())
        .map(|hash| hash.to_string())
        .map_err(|e| e.to_string())
}

pub fn verify(password: &str, stored: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(stored) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

pub fn dummy_verify(password: &str) {
    let _ = Argon2::default().hash_password(password.as_bytes());
}
