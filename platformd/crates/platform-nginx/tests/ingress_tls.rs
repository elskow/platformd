mod support;

use platform_domain::{Host, Name, Port, Route};
use platform_nginx::nginx::{self, pages, tls, CertOutcome, IssuePolicy};
use platform_nginx::protocol::{IngressMode, Options, TlsMode};
use std::collections::BTreeMap;
use std::path::Path;

fn sample_route(name: &str, host: &str, port: u16) -> Route {
    Route {
        name: Name::new(name).expect("valid name"),
        host: Host::new(host).expect("valid host"),
        port: Port::new(port).expect("valid port"),
    }
}

#[test]
fn public_mode_does_not_trust_cloudflare_headers_and_renders_tls_when_ready() {
    let dir = support::temp_dir("public-ready");
    let cert = dir.join("fullchain.pem");
    let key = dir.join("privkey.pem");
    support::generate_cert(&key, &cert, "*.apps.example.com", "*.apps.example.com", 45);

    let options = Options {
        ingress_mode: IngressMode::Public,
        tls_mode: TlsMode::Wildcard,
        dns_suffix: Some("apps.example.com".into()),
        tls_cert: Some(cert.clone()),
        tls_key: Some(key),
        console_host: Some("console.example.com".into()),
        status_bind: Some("127.0.0.1:8080".into()),
        ..Options::default()
    };

    let routes = vec![sample_route("web", "web.apps.example.com", 8101)];
    let mut certs = BTreeMap::new();
    let outcome = tls::resolve_cert("web.apps.example.com", &options, IssuePolicy::CheckOnly);
    assert!(matches!(outcome, CertOutcome::Ready(_)), "{outcome:?}");
    certs.insert("web.apps.example.com".into(), outcome);

    let rendered = nginx::render_generation_with_options(&routes, 3, &options, &certs);
    assert!(
        !rendered.contains("http_cf_connecting_ip"),
        "public mode must not trust CF-Connecting-IP"
    );
    assert!(rendered.contains("listen 443 ssl;"));
    assert!(rendered.contains("return 301 https://$host$request_uri;"));
    assert!(rendered.contains("location ^~ /.well-known/acme-challenge/"));
    assert!(rendered.contains("server_name console.example.com;"));
    assert!(rendered.contains("stub_status;"));
    assert!(rendered.contains(&format!("ssl_certificate {};", cert.display())));
    assert!(rendered.contains("proxy_set_header X-Forwarded-For $remote_addr;"));
    assert!(!rendered.contains("$proxy_add_x_forwarded_for"));
    assert!(!rendered.contains("CF-Connecting-IP"));
}

#[test]
fn public_mode_uses_remote_addr_in_both_http_and_https_blocks() {
    let dir = support::temp_dir("public-headers");
    let cert = dir.join("fullchain.pem");
    let key = dir.join("privkey.pem");
    support::generate_cert(&key, &cert, "secure.example.com", "secure.example.com", 45);
    let options = Options {
        ingress_mode: IngressMode::Public,
        tls_mode: TlsMode::External,
        acme_dir: dir.join("acme"),
        ..Options::default()
    };
    let routes = vec![
        sample_route("secure", "secure.example.com", 8101),
        sample_route("plain", "plain.example.com", 8102),
    ];
    let mut certs = BTreeMap::new();
    certs.insert(
        "secure.example.com".into(),
        CertOutcome::Ready(tls::CertPair { cert, key }),
    );
    let rendered = nginx::render_generation_with_options(&routes, 1, &options, &certs);
    assert_eq!(
        rendered
            .matches("proxy_set_header X-Forwarded-For $remote_addr;")
            .count(),
        2,
        "the HTTPS block and the HTTP-only block must use remote_addr: {rendered}"
    );
    assert!(!rendered.contains("$proxy_add_x_forwarded_for"));

    let tunnel = nginx::render(
        &[sample_route("plain", "plain.example.com", 8102)],
        Path::new("/var/www/waking"),
    );
    assert!(tunnel.contains("proxy_set_header X-Forwarded-For $platform_client_ip;"));
}

#[test]
fn wildcard_matching_only_matches_single_label_subdomain() {
    assert!(tls::matches_wildcard(
        "app.apps.example.com",
        "apps.example.com"
    ));
    assert!(!tls::matches_wildcard(
        "a.b.apps.example.com",
        "apps.example.com"
    ));
    assert!(!tls::matches_wildcard(
        "apps.example.com",
        "apps.example.com"
    ));
    assert!(!tls::matches_wildcard("evil.other.com", "apps.example.com"));
}

#[test]
fn external_acme_mode_reads_key_pem_and_certbot_uses_config_dir() {
    let dir = support::temp_dir("external-and-certbot");
    let acme_dir = dir.join("acme");
    let ext_host = acme_dir.join("app.example.com");
    std::fs::create_dir_all(&ext_host).unwrap();
    support::generate_cert(
        &ext_host.join("key.pem"),
        &ext_host.join("fullchain.pem"),
        "app.example.com",
        "app.example.com",
        45,
    );

    let ext_opts = Options {
        ingress_mode: IngressMode::Public,
        tls_mode: TlsMode::External,
        acme_dir,
        ..Options::default()
    };
    assert!(matches!(
        tls::resolve_cert("app.example.com", &ext_opts, IssuePolicy::CheckOnly),
        CertOutcome::Ready(_)
    ));

    let fixture_dir = dir.join("fixture");
    std::fs::create_dir_all(&fixture_dir).unwrap();
    let fixture_cert = fixture_dir.join("fullchain.pem");
    let fixture_key = fixture_dir.join("privkey.pem");
    support::generate_cert(
        &fixture_key,
        &fixture_cert,
        "fresh.example.com",
        "fresh.example.com",
        45,
    );
    let config_dir = dir.join("certbot-config");
    let args_log = dir.join("certbot-args.txt");
    let fake_certbot = dir.join("fake-certbot.sh");
    let script = format!(
        r#"#!/bin/sh
printf '%s\n' "$@" > {args}
config=""
host=""
while [ $# -gt 0 ]; do
  case "$1" in
    --config-dir) config="$2"; shift 2;;
    --config-dir=*) config="${{1#*=}}"; shift;;
    -d) host="$2"; shift 2;;
    *) shift;;
  esac
done
mkdir -p "$config/live/$host"
cp {cert} "$config/live/$host/fullchain.pem"
cp {key} "$config/live/$host/privkey.pem"
chmod 600 "$config/live/$host/privkey.pem"
exit 0
"#,
        args = support::shell_quote(&args_log),
        cert = support::shell_quote(&fixture_cert),
        key = support::shell_quote(&fixture_key),
    );
    support::write_script(&fake_certbot, &script);

    let cb_opts = Options {
        ingress_mode: IngressMode::Public,
        tls_mode: TlsMode::Certbot,
        acme_dir: dir.join("unused-acme"),
        certbot_config_dir: config_dir.clone(),
        acme_webroot: dir.join("webroot"),
        certbot_bin: fake_certbot,
        ..Options::default()
    };
    assert!(matches!(
        tls::resolve_cert("fresh.example.com", &cb_opts, IssuePolicy::AllowIssue),
        CertOutcome::Ready(_)
    ));
    let args = std::fs::read_to_string(&args_log).expect("certbot args recorded");
    assert!(
        args.contains("--config-dir") && args.contains(&config_dir.display().to_string()),
        "certbot must receive --config-dir: {args}"
    );
    assert!(config_dir
        .join("live/fresh.example.com/fullchain.pem")
        .is_file());
    assert!(!dir
        .join("unused-acme/fresh.example.com/fullchain.pem")
        .exists());
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one certificate-policy test covers expired, near-expiry, mismatched, and key-permission cases"
)]
fn cert_expiry_and_mismatches_resolve_pending_while_short_lived_external_stays_ready() {
    let dir = support::temp_dir("cert-validation");
    let acme_dir = dir.join("acme");
    let expired_host = acme_dir.join("expired.example.test");
    std::fs::create_dir_all(&expired_host).unwrap();
    let (exp_cert, exp_key) = support::write_expired_pair(&dir);
    std::fs::copy(&exp_cert, expired_host.join("fullchain.pem")).unwrap();
    std::fs::copy(&exp_key, expired_host.join("key.pem")).unwrap();
    support::chmod(&expired_host.join("key.pem"), 0o600);

    let ext_opts = Options {
        ingress_mode: IngressMode::Public,
        tls_mode: TlsMode::External,
        acme_dir: acme_dir.clone(),
        ..Options::default()
    };
    let expired = tls::resolve_cert("expired.example.test", &ext_opts, IssuePolicy::CheckOnly);
    assert!(matches!(expired, CertOutcome::Pending(_)), "{expired:?}");

    let certbox_opts = Options {
        ingress_mode: IngressMode::Public,
        tls_mode: TlsMode::Certbot,
        certbot_config_dir: dir.join("certbot"),
        ..Options::default()
    };
    let cb_dir = dir.join("certbot/live/expired.example.test");
    std::fs::create_dir_all(&cb_dir).unwrap();
    std::fs::copy(&exp_cert, cb_dir.join("fullchain.pem")).unwrap();
    std::fs::copy(&exp_key, cb_dir.join("privkey.pem")).unwrap();
    support::chmod(&cb_dir.join("privkey.pem"), 0o600);
    assert!(matches!(
        tls::resolve_cert(
            "expired.example.test",
            &certbox_opts,
            IssuePolicy::CheckOnly
        ),
        CertOutcome::Pending(_)
    ));

    let wildcard_opts = Options {
        ingress_mode: IngressMode::Public,
        tls_mode: TlsMode::Wildcard,
        dns_suffix: Some("example.test".into()),
        tls_cert: Some(exp_cert),
        tls_key: Some(exp_key),
        ..Options::default()
    };
    assert!(matches!(
        tls::resolve_cert(
            "expired.example.test",
            &wildcard_opts,
            IssuePolicy::CheckOnly
        ),
        CertOutcome::Pending(_)
    ));

    let near_dir = acme_dir.join("near.example.test");
    std::fs::create_dir_all(&near_dir).unwrap();
    support::generate_cert(
        &near_dir.join("key.pem"),
        &near_dir.join("fullchain.pem"),
        "near.example.test",
        "near.example.test",
        5,
    );
    let near = tls::resolve_cert("near.example.test", &ext_opts, IssuePolicy::CheckOnly);
    assert!(matches!(near, CertOutcome::Ready(_)), "{near:?}");

    let near_cb = dir.join("certbot/live/near.example.test");
    std::fs::create_dir_all(&near_cb).unwrap();
    support::generate_cert(
        &near_cb.join("privkey.pem"),
        &near_cb.join("fullchain.pem"),
        "near.example.test",
        "near.example.test",
        5,
    );
    let near_cb_outcome =
        tls::resolve_cert("near.example.test", &certbox_opts, IssuePolicy::CheckOnly);
    assert!(
        matches!(&near_cb_outcome, CertOutcome::Pending(reason) if reason.contains("30 days")),
        "{near_cb_outcome:?}"
    );

    let mismatch_dir = acme_dir.join("mismatch.example.test");
    std::fs::create_dir_all(&mismatch_dir).unwrap();
    let other_dir = dir.join("other");
    std::fs::create_dir_all(&other_dir).unwrap();
    support::generate_cert(
        &other_dir.join("key.pem"),
        &mismatch_dir.join("fullchain.pem"),
        "mismatch.example.test",
        "mismatch.example.test",
        45,
    );
    support::generate_cert(
        &mismatch_dir.join("key.pem"),
        &other_dir.join("other.pem"),
        "other.example.test",
        "other.example.test",
        45,
    );
    let mismatch = tls::resolve_cert("mismatch.example.test", &ext_opts, IssuePolicy::CheckOnly);
    assert!(
        matches!(&mismatch, CertOutcome::Pending(reason) if reason.contains("does not match")),
        "{mismatch:?}"
    );

    let perms_dir = acme_dir.join("perms.example.test");
    std::fs::create_dir_all(&perms_dir).unwrap();
    support::generate_cert(
        &perms_dir.join("key.pem"),
        &perms_dir.join("fullchain.pem"),
        "perms.example.test",
        "perms.example.test",
        45,
    );
    support::chmod(&perms_dir.join("key.pem"), 0o644);
    let perms = tls::resolve_cert("perms.example.test", &ext_opts, IssuePolicy::CheckOnly);
    assert!(
        matches!(&perms, CertOutcome::Pending(reason) if reason.contains("group or world")),
        "{perms:?}"
    );
}

#[test]
fn branded_pages_escape_html_support_overrides_and_contain_no_personal_domains() {
    let dir = support::temp_dir("pages");
    std::fs::write(dir.join("404.html"), "<h1>Custom 404</h1>").unwrap();

    let branding = pages::PageBranding {
        name: "Acme <Cloud>".into(),
        console_url: "https://console.acme.test".into(),
        support_url: "https://acme.test/help".into(),
        error_pages_dir: Some(dir),
    };
    let (waking, not_found, server_error) = pages::render_pages(&branding);
    assert!(waking.contains("Acme &lt;Cloud&gt;"));
    assert!(waking.contains("https://acme.test/help"));
    assert_eq!(not_found, "<h1>Custom 404</h1>");
    assert!(server_error.contains("Acme &lt;Cloud&gt;"));

    let defaults = pages::render_pages(&pages::PageBranding::default());
    for page in [defaults.0, defaults.1, defaults.2] {
        assert!(
            !page.contains("helmyl.com"),
            "shipped page leaked personal domain"
        );
        assert!(
            !page.contains("elskow/platformd"),
            "shipped page leaked hardcoded repo URL"
        );
    }
}

#[test]
fn default_server_block_serves_acme_and_rejects_unknown_tls_hosts() {
    let block = nginx::bootstrap::default_server_block_for(
        Path::new("/var/www/waking"),
        IngressMode::Public,
        Path::new("/var/www/acme"),
        false,
    );
    assert!(block.contains("listen 80 default_server;"));
    assert!(block.contains("location ^~ /.well-known/acme-challenge/"));
    assert!(!block.contains("443"));

    let tls_block = nginx::bootstrap::default_server_block_for(
        Path::new("/var/www/waking"),
        IngressMode::Public,
        Path::new("/var/www/acme"),
        true,
    );
    assert_eq!(
        tls_block.matches("listen 443 ssl default_server;").count(),
        1
    );
    assert_eq!(
        tls_block
            .matches("listen [::]:443 ssl default_server;")
            .count(),
        1
    );
    assert!(tls_block.contains("server_name _;"));
    assert!(tls_block.contains("ssl_reject_handshake on;"));
}

#[test]
fn console_host_collision_is_rejected_for_routes() {
    let options = Options {
        console_host: Some("console.example.test".into()),
        ..Options::default()
    };
    let collision = vec![sample_route("console", "console.example.test", 8101)];
    let err = nginx::validate_route_hosts(&options, &collision).expect_err("conflict");
    assert!(err.contains("conflicts with console_host"), "{err}");
    let distinct = vec![sample_route("app", "app.example.test", 8101)];
    assert!(nginx::validate_route_hosts(&options, &distinct).is_ok());
}

#[test]
fn command_runner_drains_large_output_and_enforces_timeout() {
    let dir = support::temp_dir("command-runner");
    let verbose = dir.join("verbose.sh");
    support::write_script(
        &verbose,
        "#!/bin/sh\nhead -c 200000 /dev/zero | tr '\\0' a\nhead -c 200000 /dev/zero | tr '\\0' b >&2\nexit 0\n",
    );
    let mut cmd = std::process::Command::new(&verbose);
    let output = nginx::command::run_output(&mut cmd, std::time::Duration::from_secs(5), "verbose")
        .expect("verbose command");
    assert!(output.success);
    assert_eq!(output.stdout.len(), 200_000);
    assert_eq!(output.stderr.len(), 200_000);

    let mut slow = std::process::Command::new("sleep");
    slow.arg("5");
    let started = std::time::Instant::now();
    let err = nginx::command::run_output(&mut slow, std::time::Duration::from_millis(200), "sleep")
        .expect_err("must time out");
    assert!(err.contains("timed out"), "{err}");
    assert!(started.elapsed() < std::time::Duration::from_secs(2));
}
