use aws_lc_rs::hmac;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Hook {
    Ping,
    Push {
        repo: String,
        branch: String,
        after: String,
        installation: Option<u64>,
    },
    Ignored(String),
}

pub(crate) fn valid_sha(raw: &str) -> bool {
    raw.len() == 40
        && raw
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

pub(crate) fn verify_signature(secret: &str, body: &[u8], header: &str) -> bool {
    let Some(hex) = header.strip_prefix("sha256=") else {
        return false;
    };
    let Some(expected) = decode_hex32(hex) else {
        return false;
    };
    let key = hmac::Key::new(hmac::HMAC_SHA256, secret.as_bytes());
    hmac::verify(&key, body, &expected).is_ok()
}

pub(crate) fn parse_event(event: &str, body: &[u8]) -> Result<Hook, String> {
    match event {
        "ping" => Ok(Hook::Ping),
        "push" => parse_push(body),
        _ => Ok(Hook::Ignored("event".to_string())),
    }
}

fn parse_push(body: &[u8]) -> Result<Hook, String> {
    let value: Value = serde_json::from_slice(body).map_err(|_| "invalid JSON body".to_string())?;
    let git_ref = required_str(&value, &["ref"])?;
    let Some(branch) = git_ref.strip_prefix("refs/heads/") else {
        return Ok(Hook::Ignored("branch".to_string()));
    };
    let after = required_str(&value, &["after"])?;
    let repo = required_str(&value, &["repository", "full_name"])?;
    let installation = optional_u64(&value, &["installation", "id"]);
    Ok(Hook::Push {
        repo: repo.to_string(),
        branch: branch.to_string(),
        after: after.to_string(),
        installation,
    })
}


fn required_str<'a>(root: &'a Value, path: &[&str]) -> Result<&'a str, String> {
    let mut current = root;
    for key in path {
        current = current
            .get(*key)
            .ok_or_else(|| format!("missing {}", path.join(".")))?;
    }
    current
        .as_str()
        .ok_or_else(|| format!("invalid {}", path.join(".")))
}

fn optional_u64(root: &Value, path: &[&str]) -> Option<u64> {
    let mut current = root;
    for key in path {
        current = current.get(*key)?;
    }
    current.as_u64()
}

fn decode_hex32(raw: &str) -> Option<[u8; 32]> {
    if raw.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    let bytes = raw.as_bytes();
    for (index, slot) in out.iter_mut().enumerate() {
        let hi = hex_nibble(bytes[index * 2])?;
        let lo = hex_nibble(bytes[index * 2 + 1])?;
        *slot = (hi << 4) | lo;
    }
    Some(out)
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sign(secret: &str, body: &[u8]) -> String {
        let key = hmac::Key::new(hmac::HMAC_SHA256, secret.as_bytes());
        let tag = hmac::sign(&key, body);
        let mut out = String::from("sha256=");
        for byte in tag.as_ref() {
            use std::fmt::Write as _;
            let _ = write!(out, "{byte:02x}");
        }
        out
    }

    #[test]
    fn signature_verification_is_exact_and_lowercase() {
        let body = br#"{"ok":true}"#;
        let sig = sign("secret", body);
        assert!(verify_signature("secret", body, &sig));
        assert!(!verify_signature("wrong", body, &sig));
        assert!(!verify_signature("secret", body, &sig.to_ascii_uppercase()));
        assert!(!verify_signature("secret", body, "sha256=short"));
    }

    #[test]
    fn parses_push_events() {
        assert_eq!(parse_event("ping", b""), Ok(Hook::Ping));
        assert_eq!(
            parse_event("issues", b"{}"),
            Ok(Hook::Ignored("event".to_string()))
        );
        let push = br#"{"ref":"refs/heads/main","after":"0123456789abcdef0123456789abcdef01234567","repository":{"full_name":"acme/app"},"installation":{"id":42}}"#;
        assert!(matches!(
            parse_event("push", push),
            Ok(Hook::Push { branch, installation: Some(42), .. }) if branch == "main"
        ));
    }
}
