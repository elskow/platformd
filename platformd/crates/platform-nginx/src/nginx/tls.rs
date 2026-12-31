use crate::nginx::command::run_output;
use crate::protocol::{Options, TlsMode};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

const CERTBOT_TIMEOUT: Duration = Duration::from_secs(60);
const OPENSSL_TIMEOUT: Duration = Duration::from_secs(10);
const RENEWAL_WINDOW_SECS: &str = "2592000";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertPair {
    pub cert: PathBuf,
    pub key: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssuePolicy {
    CheckOnly,
    AllowIssue,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CertOutcome {
    Ready(CertPair),
    Pending(String),
}

pub fn matches_wildcard(host: &str, suffix: &str) -> bool {
    let host = host.trim_matches('.').to_ascii_lowercase();
    let suffix = suffix.trim_matches('.').to_ascii_lowercase();
    if suffix.is_empty() {
        return false;
    }
    let needle = format!(".{suffix}");
    match host.strip_suffix(&needle) {
        Some(prefix) => !prefix.is_empty() && !prefix.contains('.'),
        None => false,
    }
}

fn safe_host_segment(host: &str) -> Result<String, String> {
    let clean = host.trim().to_ascii_lowercase();
    if clean.is_empty() || clean.len() > 253 {
        return Err("invalid host length".to_string());
    }
    if clean.contains('/') || clean.contains('\\') || clean.contains("..") {
        return Err(format!("unsafe host name: {clean:?}"));
    }
    if !clean
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
    {
        return Err(format!("invalid characters in host name: {clean:?}"));
    }
    Ok(clean)
}

fn cert_dir(host: &str, options: &Options) -> PathBuf {
    match options.tls_mode {
        TlsMode::Certbot => options.certbot_config_dir.join("live").join(host),
        TlsMode::External | TlsMode::Wildcard => options.acme_dir.join(host),
    }
}

fn first_line(bytes: &[u8], fallback: &str) -> String {
    let text = String::from_utf8_lossy(bytes);
    let line = text.lines().map(str::trim).find(|line| !line.is_empty());
    line.unwrap_or(fallback).to_string()
}

fn openssl(
    options: &Options,
    args: &[&str],
    label: &str,
) -> Result<crate::nginx::command::CommandOutput, String> {
    let mut command = Command::new(&options.openssl_bin);
    command.args(args);
    run_output(&mut command, OPENSSL_TIMEOUT, label)
}

fn validate_pair(host: &str, pair: CertPair, options: &Options) -> Result<CertPair, String> {
    super::validate_directive_path(&pair.cert)?;
    super::validate_directive_path(&pair.key)?;
    let key_meta = std::fs::metadata(&pair.key)
        .map_err(|e| format!("cannot inspect private key {}: {e}", pair.key.display()))?;
    if !key_meta.is_file() {
        return Err(format!("private key is not a file: {}", pair.key.display()));
    }
    if key_meta.permissions().mode() & 0o077 != 0 {
        return Err(format!(
            "private key {} is group or world accessible",
            pair.key.display()
        ));
    }
    let cert = pair
        .cert
        .to_str()
        .ok_or_else(|| "cert path is not UTF-8".to_string())?;
    let key = pair
        .key
        .to_str()
        .ok_or_else(|| "key path is not UTF-8".to_string())?;

    let expiry = openssl(
        options,
        &["x509", "-in", cert, "-checkend", "0", "-noout"],
        "openssl x509 -checkend",
    )?;
    if !expiry.success {
        return Err(format!(
            "certificate for {host} is expired or invalid: {}",
            first_line(&expiry.stderr, "checkend failed")
        ));
    }
    let covered = openssl(
        options,
        &["x509", "-in", cert, "-checkhost", host, "-noout"],
        "openssl x509 -checkhost",
    )?;
    if !covered.success {
        return Err(format!(
            "certificate for {} does not cover {host}: {}",
            pair.cert.display(),
            first_line(&covered.stderr, "host check failed")
        ));
    }
    let cert_pub = openssl(
        options,
        &["x509", "-in", cert, "-pubkey", "-noout"],
        "openssl x509 -pubkey",
    )?;
    if !cert_pub.success {
        return Err(format!(
            "cannot read public key from {}: {}",
            pair.cert.display(),
            first_line(&cert_pub.stderr, "pubkey failed")
        ));
    }
    let key_pub = openssl(
        options,
        &["pkey", "-in", key, "-pubout"],
        "openssl pkey -pubout",
    )?;
    if !key_pub.success {
        return Err(format!(
            "cannot read public key from {}: {}",
            pair.key.display(),
            first_line(&key_pub.stderr, "pubkey failed")
        ));
    }
    if cert_pub.stdout != key_pub.stdout {
        return Err(format!(
            "certificate {} does not match private key {}",
            pair.cert.display(),
            pair.key.display()
        ));
    }

    let renewal = openssl(
        options,
        &[
            "x509",
            "-in",
            cert,
            "-checkend",
            RENEWAL_WINDOW_SECS,
            "-noout",
        ],
        "openssl x509 -checkend",
    )?;
    if !renewal.success {
        if options.tls_mode == TlsMode::Certbot {
            return Err(format!("certificate for {host} expires within 30 days"));
        }
        eprintln!(
            "platform-nginx: warning: certificate for {host} expires within 30 days; no renewal mechanism for {:?} mode",
            options.tls_mode
        );
    }
    Ok(pair)
}

fn existing_cert(host: &str, options: &Options) -> Result<CertPair, String> {
    let dir = cert_dir(host, options);
    let cert = dir.join("fullchain.pem");
    if !cert.is_file() {
        return Err(format!("certificate for {host} is not provisioned"));
    }
    let key_candidates: [&str; 2] = match options.tls_mode {
        TlsMode::External => ["key.pem", "privkey.pem"],
        TlsMode::Certbot | TlsMode::Wildcard => ["privkey.pem", "key.pem"],
    };
    for name in key_candidates {
        let key = dir.join(name);
        if key.is_file() {
            return validate_pair(host, CertPair { cert, key }, options);
        }
    }
    Err(format!(
        "private key for {host} is missing in {}",
        dir.display()
    ))
}

pub fn resolve_cert(host: &str, options: &Options, policy: IssuePolicy) -> CertOutcome {
    let host = match safe_host_segment(host) {
        Ok(host) => host,
        Err(reason) => return CertOutcome::Pending(reason),
    };

    let mut wildcard_error = None;
    if options.tls_mode == TlsMode::Wildcard {
        if let (Some(cert), Some(key), Some(suffix)) = (
            options.tls_cert.as_deref(),
            options.tls_key.as_deref(),
            options.dns_suffix.as_deref(),
        ) {
            if matches_wildcard(&host, suffix) && cert.is_file() && key.is_file() {
                match validate_pair(
                    &host,
                    CertPair {
                        cert: cert.to_path_buf(),
                        key: key.to_path_buf(),
                    },
                    options,
                ) {
                    Ok(pair) => return CertOutcome::Ready(pair),
                    Err(reason) => wildcard_error = Some(reason),
                }
            }
        }
    }

    let existing_error = match existing_cert(&host, options) {
        Ok(pair) => return CertOutcome::Ready(pair),
        Err(reason) => reason,
    };

    let allow_issue = policy == IssuePolicy::AllowIssue && options.tls_mode == TlsMode::Certbot;
    if allow_issue {
        match issue_certbot(&host, options) {
            Ok(()) => match existing_cert(&host, options) {
                Ok(pair) => return CertOutcome::Ready(pair),
                Err(reason) => {
                    return CertOutcome::Pending(format!(
                        "certbot succeeded but certificate is unusable: {reason}"
                    ))
                }
            },
            Err(reason) => return CertOutcome::Pending(reason),
        }
    }

    CertOutcome::Pending(wildcard_error.unwrap_or(existing_error))
}

fn issue_certbot(host: &str, options: &Options) -> Result<(), String> {
    super::validate_directive_path(&options.acme_webroot)?;
    super::validate_directive_path(&options.certbot_config_dir)?;
    std::fs::create_dir_all(&options.acme_webroot)
        .map_err(|e| format!("{}: {e}", options.acme_webroot.display()))?;
    let webroot = options
        .acme_webroot
        .to_str()
        .ok_or_else(|| "acme webroot must be valid UTF-8".to_string())?;
    let config_dir = options
        .certbot_config_dir
        .to_str()
        .ok_or_else(|| "certbot config dir must be valid UTF-8".to_string())?;

    let mut command = Command::new(&options.certbot_bin);
    command.args([
        "certonly",
        "--webroot",
        "-w",
        webroot,
        "--config-dir",
        config_dir,
        "-d",
        host,
        "--non-interactive",
        "--agree-tos",
        "--keep-until-expiring",
    ]);
    if let Some(email) = options
        .acme_email
        .as_deref()
        .map(str::trim)
        .filter(|e| !e.is_empty())
    {
        command.args(["--email", email]);
    } else {
        command.arg("--register-unsafely-without-email");
    }

    let output = run_output(&mut command, CERTBOT_TIMEOUT, "certbot")?;
    if output.success {
        return Ok(());
    }
    Err(format!(
        "certbot failed: {}",
        first_line(&output.stderr, "certbot exited with an error")
    ))
}
