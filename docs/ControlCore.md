# platformd — Control-Plane Core Design

## 1. Repo Layout & Module Responsibilities

Rust workspace, edition 2024. stdlib + small focused crates (`serde`/`serde_yml`
for parsing, `tokio` only for the HTTP listener, `clap` for the CLI). No async
runtime beyond the API server: the reconciler is a synchronous loop.

```
platformd/
├── Cargo.toml                      # workspace: [platformd], [crates/*]
├── crates/
│   ├── platformd/                  # bin crate
│   │   └── src/
│   │       ├── main.rs             # entrypoint: config load, singleflight start, signal handling
│   │       ├── doctor.rs           # `platformd doctor` self-check subcommand
│   │       └── api/                # HTTP API + dashboard (see ApiSecurity.md)
│   ├── spec/                       # crates/spec
│   │   └── src/
│   │       ├── appsyaml.rs         # AppsFile, AppSpec parsing + static validation
│   │       ├── budget.rs           # MemoryMax sum enforcement, port allocator checks
│   │       └── types.rs            # AppSpec, ValidationError
│   ├── gitops/                     # crates/gitops
│   │   └── src/
│   │       ├── repo.rs             # clone / fetch / ff-only pull (shell out to git), dirty-tree guard
│   │       ├── auth.rs             # deploy-token URL rewriting, token never logged
│   │       └── lock.rs             # flock-based apply lock (rustix::fs::flock)
│   ├── render/                     # crates/render
│   │   └── src/
│   │       ├── engine.rs           # template execution, checksum compare, atomic write (tempfile + rename)
│   │       ├── templates/
│   │       │   ├── app.container.tmpl
│   │       │   ├── app.socket.tmpl
│   │       │   └── vhost.conf.tmpl
│   │       └── templates.rs        # include_str! templates, minimal mustache-style substitution
│   ├── systemd/                    # crates/systemd
│   │   └── src/
│   │       ├── userctl.rs          # systemctl --user wrappers (show, daemon-reload, start/stop)
│   │       └── properties.rs       # typed parse of `show` output
│   ├── nginx/                      # crates/nginx
│   │   └── src/
│   │       ├── helper.rs           # invoke nginx-test / nginx-reload via sudo
│   │       └── staging.rs          # staging dir lifecycle
│   ├── reconcile/                  # crates/reconcile
│   │   └── src/
│   │       ├── reconciler.rs       # main loop, converge algorithm
│   │       ├── state.rs            # observed-state collection
│   │       ├── fsm.rs              # per-app finite state machine
│   │       └── plan.rs             # desired-vs-observed diff → Vec<Action>
│   └── journal/                    # crates/journal
│       └── src/
│           └── log.rs              # structured tracing → journald (tracing-journald) or stderr fallback
└── templates/  (in portfolio-infra repo, not here — see §4)
```

Module responsibilities stay one-directional: `reconcile` orchestrates; `spec`,
`gitops`, `render`, `systemd`, `nginx`, `journal` are leaf crates with no
dependencies on each other except `journal` (used by all). `reconcile` is the
only crate that depends on more than two of them.

Core traits (in `reconcile`):

```rust
#[async_trait::async_trait]
pub trait Applier {
    async fn render(&self, spec: &spec::AppSpec) -> Result<bool>;
    async fn reload_user_units(&self) -> Result<()>;
    async fn restart_app(&self, name: &str) -> Result<()>;
    async fn stop_app(&self, name: &str) -> Result<()>;
    async fn prune_app(&self, name: &str) -> Result<()>;
    async fn reload_nginx(&self, vhosts: &[String]) -> Result<()>;
}

pub trait Observer {
    fn observe_unit(&self, name: &str) -> Result<UnitState>;      // systemctl --user show
    fn list_rendered(&self) -> Result<HashMap<String, String>>;   // unit name -> sha256 of rendered file
    fn list_running(&self) -> Result<HashMap<String, String>>;    // container name -> image digest
}
```

---

## 2. Reconciler Loop

### 2.1 Desired state

GitOps source: `portfolio-infra` repo, branch `main`, pulled every 2 min (`sync_interval = "2m"` in config.toml).

`apps.yaml` schema (parsed into `spec.AppSpec`):

```yaml
apps:
  - name: go-hello
    image: ghcr.io/helmyl/go-hello@sha256:ab12cd34...   # digest REQUIRED
    port: 8101                    # 8100-8199, unique
    mem: 64M                      # systemd MemoryMax syntax
    cpu: 0.25                     # CPUQuota
    idle_timeout: 10m
    cold_start_budget: 15s
    health_path: /healthz
```

Validation rules (all run before any mutation; a single failing app blocks the whole apply — all-or-nothing):

| Rule | Failure behavior |
|---|---|
| `name` matches `^[a-z][a-z0-9-]{1,30}[a-z0-9]$` | reject whole file |
| digest pin: image must contain `@sha256:[0-9a-f]{64}` | reject |
| port in `[8100, 8199]`, unique across apps | reject on duplicate/range |
| per-profile mem bounds: Go/Rust ≥64M, Bun ≥128M, Node/Python ≥256M, Elixir ≥384M, JVM ≥512M | reject (profile inferred from an optional `profile:` field, default `node`) |
| Σ MemoryMax ≤ 1.5 GB (`spec::validate_budget`) | reject |
| `idle_timeout`, `cold_start_budget` parseable durations | reject |
| unknown top-level keys | reject (serde `#[serde(deny_unknown_fields)]` on every struct) |

### 2.2 Observed state

Collected in one pass per cycle:

- **Units**: `systemctl --user show <name>.service <name>.socket --property=ActiveState,SubState,ExecMainPID,MemoryCurrent,FragmentPath,NRestarts --no-pager` parsed by `systemd.properties`.
- **Rendered units**: walk `~/.config/containers/systemd/` and `~/.config/systemd/user/`, sha256 each file.
- **Containers**: `podman ps -a --format '{{.Names}} {{.Image}} {{.State}}'` (user session podman).
- **Nginx**: hash of the live vhost dir contents via the helper contract (§6).

### 2.3 Converge algorithm (fixed ordering)

```rust
pub fn converge(&mut self, ctx: &Ctx) -> Result<()> {
    // 1. ACQUIRE apply lock (flock). If held: log and skip this tick.
    if self.lock.try_acquire().is_err() {
        return Err(Error::ApplyInProgress);
    }

    // 2. PULL git (ff-only). No new commits + no dirty flag => nothing to do, but
    //    still run self-heal check below (cheap).
    let (desired, changed) = self.git.sync()?;

    // 3. RENDER all units to staging, compute checksums, atomically promote.
    //    On ANY render/template error: abort, keep old units running, alert.
    let plan = Plan::build(&desired, &self.observer)?;

    // 4. VALIDATE (spec rules against desired + budget check) — done inside step 2/3.

    // 5. DAEMON-RELOAD once if any unit file changed (single reload, not per-app).
    if plan.units_changed {
        self.systemd.daemon_reload()?;
    }

    // 6. APPLY in order:
    for action in &plan.actions {
        // a. stop/restart only apps whose unit content hash changed or spec changed
        // b. start new apps' sockets (socket activation = the "start")
        // c. PRUNE removed apps LAST (after all new/changed apps are healthy
        //    is NOT required — prune is independent and safe at the end)
    }

    // 7. NGINX: render vhosts to staging, call helper: nginx-test -> swap -> reload.
    //    If test fails: keep old vhosts, mark reconcile failed, do NOT swap.

    // 8. Record success watermark (last applied commit) to state file.
    self.record_watermark()?;
    Ok(())
}
```

Ordering rationale: render→validate→reload→diff→restart-changed→prune