# platformd — Control-Plane Core Design

## 1. Repo Layout & Module Responsibilities

```
platformd/
├── go.mod                          # module helmyl.com/platformd (Go 1.23+, stdlib-first)
├── cmd/platformd/main.go           # entrypoint: config load, singleflight start, signal handling
├── cmd/platformd/doctor.go         # `platformd doctor` self-check subcommand
├── internal/
│   ├── config/
│   │   ├── config.go               # Config struct, ~/.config/platformd/config.toml loader
│   │   └── config_test.go
│   ├── spec/
│   │   ├── appsyaml.go             # AppsFile, AppSpec parsing + static validation
│   │   ├── budget.go               # MemoryMax sum enforcement, port allocator checks
│   │   └── spec_test.go
│   ├── gitops/
│   │   ├── repo.go                 # clone / fetch / ff-only pull, dirty-tree guard
│   │   ├── auth.go                 # deploy-token URL rewriting, token never logged
│   │   └── lock.go                 # flock-based apply lock
│   ├── render/
│   │   ├── engine.go               # template execution, checksum compare, atomic write
│   │   ├── templates/
│   │   │   ├── app.container.tmpl
│   │   │   ├── app.socket.tmpl
│   │   │   └── vhost.conf.tmpl
│   │   └── render_test.go
│   ├── systemd/
│   │   ├── userctl.go              # systemctl --user wrappers (show, daemon-reload, start/stop)
│   │   └── properties.go           # typed parse of `show` output
│   ├── nginx/
│   │   ├── helper.go               # invoke nginx-test / nginx-reload via sudo
│   │   └── staging.go              # staging dir lifecycle
│   ├── reconcile/
│   │   ├── reconciler.go           # main loop, converge algorithm
│   │   ├── state.go                # observed-state collection
│   │   ├── fsm.go                  # per-app finite state machine
│   │   └── plan.go                 # desired-vs-observed diff → []Action
│   └── journal/
│       └── log.go                  # structured slog handler → journald (native fields)
└── templates/  (in portfolio-infra repo, not here — see §4)
```

Module responsibilities stay one-directional: `reconcile` orchestrates; `spec`, `gitops`, `render`, `systemd`, `nginx`, `journal` are leaf packages with no imports of each other except `journal` (used by all). `reconcile` is the only package that imports more than two of them.

Core interfaces (in `reconcile`):

```go
type Applier interface {
    Render(spec *spec.AppSpec) (changed bool, err error)
    ReloadUserUnits(ctx context.Context) error
    RestartApp(ctx context.Context, name string) error
    StopApp(ctx context.Context, name string) error
    PruneApp(ctx context.Context, name string) error
    ReloadNginx(ctx context.Context, vhosts []string) error
}

type Observer interface {
    ObserveUnit(name string) (UnitState, error)   // systemctl --user show
    ListRendered() (map[string]string, error)     // unit name -> sha256 of rendered file
    ListRunning() (map[string]string, error)      // container name -> image digest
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
| Σ MemoryMax ≤ 1.5 GB (`spec.ValidateBudget`) | reject |
| `idle_timeout`, `cold_start_budget` parseable durations | reject |
| unknown top-level keys | reject (strict `yaml.Decoder.KnownFields(true)`) |

### 2.2 Observed state

Collected in one pass per cycle:

- **Units**: `systemctl --user show <name>.service <name>.socket --property=ActiveState,SubState,ExecMainPID,MemoryCurrent,FragmentPath,NRestarts --no-pager` parsed by `systemd.properties`.
- **Rendered units**: walk `~/.config/containers/systemd/` and `~/.config/systemd/user/`, sha256 each file.
- **Containers**: `podman ps -a --format '{{.Names}} {{.Image}} {{.State}}'` (user session podman).
- **Nginx**: hash of the live vhost dir contents via the helper contract (§6).

### 2.3 Converge algorithm (fixed ordering)

```go
func (r *Reconciler) converge(ctx context.Context) error {
    // 1. ACQUIRE apply lock (flock). If held: log and skip this tick.
    if err := r.lock.TryAcquire(); err != nil { return ErrApplyInProgress }

    // 2. PULL git (ff-only). No new commits + no dirty flag => nothing to do, but
    //    still run self-heal check below (cheap).
    desired, changed, err := r.git.Sync()

    // 3. RENDER all units to staging, compute checksums, atomically promote.
    //    On ANY render/template error: abort, keep old units running, alert.
    plan, err := r.plan.Build(desired, r.observer)

    // 4. VALIDATE (spec rules against desired + budget check) — done inside step 2/3.

    // 5. DAEMON-RELOAD once if any unit file changed (single reload, not per-app).
    if plan.UnitsChanged { r.systemd.DaemonReload() }

    // 6. APPLY in order:
    for _, a := range plan.Actions {
        // a. stop/restart only apps whose unit content hash changed or spec changed
        // b. start new apps' sockets (socket activation = the "start")
        // c. PRUNE removed apps LAST (after all new/changed apps are healthy
        //    is NOT required — prune is independent and safe at the end)
    }

    // 7. NGINX: render vhosts to staging, call helper: nginx-test -> swap -> reload.
    //    If test fails: keep old vhosts, mark reconcile failed, do NOT swap.

    // 8. Record success watermark (last applied commit) to state file.
    return nil
}
```

Ordering rationale: render→validate→reload→diff→restart-changed→prune