mod support;

use platform_domain::{Host, Name, Port, Route};
use platform_hpl::{Request, Response};
use std::io::{BufRead, BufReader, Read as _, Write};
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

struct Helper {
    child: Child,
    dir: PathBuf,
    socket: PathBuf,
}

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn route(host: &str) -> Route {
    Route {
        name: Name::new("worker-app").expect("valid name"),
        host: Host::new(host).expect("valid host"),
        port: Port::new(8101).expect("valid port"),
    }
}

fn spawn_helper(tag: &str, extra_args: &[String], envs: &[(&str, &str)]) -> Helper {
    let dir = support::temp_dir(tag);
    let socket = dir.join("helper.sock");
    let nginx_root = dir.join("nginx");
    let waking_root = dir.join("waking");
    let fake_nginx = dir.join("fake-nginx");
    let fake_systemctl = dir.join("fake-systemctl");
    support::write_script(&fake_nginx, "#!/bin/sh\nexit 0\n");
    support::write_script(&fake_systemctl, "#!/bin/sh\nexit 0\n");
    let log = std::fs::File::create(dir.join("helper.log")).expect("helper log");
    let uid = std::fs::metadata(&dir)
        .expect("helper dir metadata")
        .uid()
        .to_string();
    let mut command = Command::new(env!("CARGO_BIN_EXE_platform-nginx"));
    command
        .args([
            "--socket",
            socket.to_str().expect("socket utf-8"),
            "--nginx-root",
            nginx_root.to_str().expect("nginx root utf-8"),
            "--waking-root",
            waking_root.to_str().expect("waking root utf-8"),
            "--ingress-mode",
            "public",
        ])
        .args(extra_args)
        .env("PLATFORM_APPS_UID", uid)
        .env("PLATFORM_NGINX_BIN", &fake_nginx)
        .env("PLATFORM_SYSTEMCTL_BIN", &fake_systemctl)
        .stdout(Stdio::null())
        .stderr(Stdio::from(log));
    for (key, value) in envs {
        command.env(key, value);
    }
    let child = command.spawn().expect("spawn platform-nginx helper");
    Helper { child, dir, socket }
}

fn send_request(socket: &Path, request: &Request) -> Result<Response, String> {
    let wire = request.encode().map_err(|e| e.to_string())?;
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut stream = loop {
        match UnixStream::connect(socket) {
            Ok(stream) => break stream,
            Err(e) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(50));
                let _ = e;
            }
            Err(e) => return Err(format!("connect {}: {e}", socket.display())),
        }
    };
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .map_err(|e| e.to_string())?;
    stream
        .write_all(wire.as_bytes())
        .map_err(|e| e.to_string())?;
    stream.flush().map_err(|e| e.to_string())?;
    let mut reader = BufReader::new((&stream).take(64 * 1024));
    let mut response = String::new();
    reader.read_line(&mut response).map_err(|e| e.to_string())?;
    let mut tail = String::new();
    reader.read_line(&mut tail).map_err(|e| e.to_string())?;
    response.push_str(&tail);
    Response::decode(&response).map_err(|e| e.to_string())
}

fn wait_until(deadline: Duration, mut check: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + deadline;
    while Instant::now() < end {
        if check() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    check()
}

fn certbot_script(
    dir: &Path,
    fixture_cert: &Path,
    fixture_key: &Path,
    log: &Path,
    sleep_secs: u32,
) -> PathBuf {
    let script = dir.join("fake-certbot");
    let body = format!(
        r#"#!/bin/sh
printf '%s\n' "$@" >> {log}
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
sleep {sleep_secs}
mkdir -p "$config/live/$host"
cp {cert} "$config/live/$host/fullchain.pem"
cp {key} "$config/live/$host/privkey.pem"
chmod 600 "$config/live/$host/privkey.pem"
exit 0
"#,
        log = support::shell_quote(log),
        cert = support::shell_quote(fixture_cert),
        key = support::shell_quote(fixture_key),
    );
    support::write_script(&script, &body);
    script
}

#[test]
fn public_apply_returns_before_certbot_finishes_and_tls_appears_later() {
    let dir = support::temp_dir("worker-async");
    let host = "slow.example.test";
    let fixture_dir = dir.join("fixture");
    std::fs::create_dir_all(&fixture_dir).unwrap();
    let fixture_cert = fixture_dir.join("fullchain.pem");
    let fixture_key = fixture_dir.join("privkey.pem");
    support::generate_cert(&fixture_key, &fixture_cert, host, host, 45);
    let config_dir = dir.join("certbot-config");
    let args_log = dir.join("certbot-async.args");
    let script = certbot_script(&dir, &fixture_cert, &fixture_key, &args_log, 2);

    let extra = vec![
        "--tls-mode".into(),
        "certbot".into(),
        "--certbot-config-dir".into(),
        config_dir.to_string_lossy().into_owned(),
        "--acme-webroot".into(),
        dir.join("webroot").to_string_lossy().into_owned(),
        "--certbot-bin".into(),
        script.to_string_lossy().into_owned(),
    ];
    let helper = spawn_helper("worker-async-helper", &extra, &[]);
    let request = Request::Apply {
        generation: 1,
        routes: vec![route(host)],
    };
    let started = Instant::now();
    let response = send_request(&helper.socket, &request).expect("apply request");
    let elapsed = started.elapsed();
    assert_eq!(response, Response::Applied);
    assert!(
        elapsed < Duration::from_millis(1500),
        "Apply waited for certbot: {elapsed:?}"
    );
    let active = helper.dir.join("nginx/active/routes.conf");
    let initial = std::fs::read_to_string(&active).expect("initial config");
    assert!(
        !initial.contains("listen 443 ssl;"),
        "initial config must be HTTP-only"
    );

    let published = wait_until(Duration::from_secs(8), || {
        std::fs::read_to_string(&active).is_ok_and(|config| config.contains("listen 443 ssl;"))
    });
    if !published {
        let log = std::fs::read_to_string(helper.dir.join("helper.log")).unwrap_or_default();
        panic!("TLS config was not published after certbot finished; helper log:\n{log}");
    }
    assert!(config_dir
        .join("live")
        .join(host)
        .join("fullchain.pem")
        .is_file());
    let args = std::fs::read_to_string(&args_log).expect("certbot args");
    assert!(
        args.contains("--config-dir") && args.contains(&config_dir.display().to_string()),
        "certbot must be passed --config-dir: {args}"
    );
}

#[test]
fn failed_certbot_issuance_retries_after_backoff_and_stops_after_success() {
    let dir = support::temp_dir("worker-retry");
    let host = "retry.example.test";
    let fixture_dir = dir.join("fixture");
    std::fs::create_dir_all(&fixture_dir).unwrap();
    let fixture_cert = fixture_dir.join("fullchain.pem");
    let fixture_key = fixture_dir.join("privkey.pem");
    support::generate_cert(&fixture_key, &fixture_cert, host, host, 45);
    let config_dir = dir.join("certbot-config");
    let args_log = dir.join("certbot-retry.args");
    let count_file = dir.join("invocations");
    let script = dir.join("fake-certbot-retry");
    let body = format!(
        r#"#!/bin/sh
echo invocation >> {count}
printf '%s\n' "$@" >> {log}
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
n=$(wc -l < {count})
if [ "$n" -le 2 ]; then
  echo "simulated certbot failure $n" >&2
  exit 1
fi
mkdir -p "$config/live/$host"
cp {cert} "$config/live/$host/fullchain.pem"
cp {key} "$config/live/$host/privkey.pem"
chmod 600 "$config/live/$host/privkey.pem"
exit 0
"#,
        count = support::shell_quote(&count_file),
        log = support::shell_quote(&args_log),
        cert = support::shell_quote(&fixture_cert),
        key = support::shell_quote(&fixture_key),
    );
    support::write_script(&script, &body);

    let extra = vec![
        "--tls-mode".into(),
        "certbot".into(),
        "--certbot-config-dir".into(),
        config_dir.to_string_lossy().into_owned(),
        "--acme-webroot".into(),
        dir.join("webroot").to_string_lossy().into_owned(),
        "--certbot-bin".into(),
        script.to_string_lossy().into_owned(),
    ];
    let helper = spawn_helper(
        "worker-retry-helper",
        &extra,
        &[("PLATFORM_NGINX_CERTBOT_RETRY_SECS", "1")],
    );
    let response = send_request(
        &helper.socket,
        &Request::Apply {
            generation: 1,
            routes: vec![route(host)],
        },
    )
    .expect("apply");
    assert_eq!(response, Response::Applied);
    let active = helper.dir.join("nginx/active/routes.conf");
    let published = wait_until(Duration::from_secs(8), || {
        let count = std::fs::read_to_string(&count_file).map_or(0, |raw| raw.lines().count());
        let tls =
            std::fs::read_to_string(&active).is_ok_and(|config| config.contains("listen 443 ssl;"));
        count >= 3 && tls
    });
    if !published {
        let log = std::fs::read_to_string(helper.dir.join("helper.log")).unwrap_or_default();
        let count = std::fs::read_to_string(&count_file).unwrap_or_default();
        panic!("certbot did not succeed after retries; count={count:?}, log:\n{log}");
    }
    std::thread::sleep(Duration::from_millis(1500));
    let count = std::fs::read_to_string(&count_file)
        .unwrap()
        .lines()
        .count();
    assert_eq!(count, 3, "worker must stop invoking certbot after success");
}

#[test]
fn apply_rejects_route_host_equal_to_console_host() {
    let extra = vec![
        "--no-reload".into(),
        "--console-host".into(),
        "console.example.test".into(),
    ];
    let helper = spawn_helper("worker-console-collision", &extra, &[]);
    let response = send_request(
        &helper.socket,
        &Request::Apply {
            generation: 1,
            routes: vec![route("console.example.test")],
        },
    )
    .expect("apply collision");
    match response {
        Response::Error { message } => {
            assert!(message.contains("conflicts with console_host"), "{message}");
        }
        other => panic!("expected rejection, got {other:?}"),
    }
}
