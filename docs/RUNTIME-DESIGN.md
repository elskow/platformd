# Serverless hosting runtime: technical design

v3.5 draft · owner helmyl · 2026-11-24 · supersedes v3.4, v3.3 and the v2 docs

| Item        | Detail                                                                                                                                                                                                                                                       |
| ----------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Status      | v3.5 draft. A readability rewrite of v3.4, plus the fixes and additions listed in Appendix A. The workload unix user is `apps` (renamed from `demo` in v3.4).                                                                                                |
| Blocking    | The open items in §14 must close before implementation.                                                                                                                                                                                                      |
| How to read | Part I (§1–10) describes behavior and is enough to understand the system. Part II (§11–12) holds the implementation contracts: the helper wire protocol and the zero-allocation design. Part III (§13–15) has acceptance criteria, open items and decisions. |

## 1. Summary

This is a serverless hosting runtime for a single node. Workloads are declared in one local `apps.yaml`, stopped when idle, and woken by the first request. Multi-node scheduling is a later layer, not a v1 property (§2).

Four ideas carry the whole design:

1. **`apps.yaml` owns desired state.** One local file, edited directly or through the console.
2. **A reconciler makes the node match the spec.** A small Rust daemon, `platformd`, does this every 2 minutes or on demand (§8).
3. **The socket never sleeps.** systemd holds each workload's TCP socket open forever, so a connection always succeeds. A small bridge wakes the container on demand and exits when traffic stops (§4).
4. **One small root helper.** Only `platform-nginx` touches nginx, and it accepts only a validated table of names and ports (§11).

**Engineering stance: high quality, low memory footprint.** `platformd`'s hot path (sampler, API, logger) makes zero heap allocations after startup. The main reason is determinism, not saved bytes (§12.1).

### Glossary

| Term                | Meaning                                                                                                             |
| ------------------- | ------------------------------------------------------------------------------------------------------------------- |
| Node                | The single machine everything runs on.                                                                              |
| Workload            | One app declared in `apps.yaml`. It owns a name and a port for life.                                                |
| Container           | The rootless Podman container running a workload's image, as quadlet service `app-NAME.service`.                    |
| Socket unit         | `app-NAME.socket`. Listens on `127.0.0.1:81NN` and never stops.                                                     |
| Bridge              | `app-NAME-bridge.service`, a `systemd-socket-proxyd` that forwards 81NN to 91NN and exits when idle.                |
| Tick                | One reconcile pass (§8).                                                                                            |
| Routed workload     | A workload that gets an nginx vhost: it is in the new spec, is not `unconfigured`, and has units installed.         |
| Slot                | An index 0–23 into the fixed-capacity arrays used by the hot path (§12.5). Assigned by the applier.                 |
| Generation (gen)    | The version number of a routes table and of the nginx config rendered from it.                                      |
| Hot path, slow path | Hot path: sampler, API, logger, snapshot writer. Zero allocation. Slow path: the applier, which may allocate (§12). |

## 2. Scope

Priorities:

- `apps.yaml` owns desired state, and `platformd` reconciles the node to it.
- Cold start is bounded by a per-workload budget and measured per profile.
- The API and dashboard are loopback-only, with one admin.
- Root code is one small helper.
- The hot path makes zero heap allocations after startup.

Non-goals for this revision: multi-node scheduling, external database, message bus, multiple admins, per-workload uid isolation, hostile-workload hardening beyond the container boundary, DDoS hardening, image scanning, Kubernetes.

There is no metrics exporter. The dashboard polls `/api/apps` (§9), and that snapshot is the only observability surface the runtime exposes (ADR-027). Adding an exporter is not planned.

## 3. Components and trust

| Component              | Runs as                                    | Job                                                                                                                           |
| ---------------------- | ------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------- |
| `platformd`            | `apps`, as a host daemon (not a container) | Applies desired state, observes the runtime, serves the API and dashboard on `127.0.0.1:8200`, publishes the status snapshot. |
| `platform-nginx`       | root                                       | The only root code path. Owns nginx routes and reload. Under 800 lines of Rust.                                               |
| Workload containers    | `apps`, rootless Podman                    | One quadlet service `app-NAME.service` per workload.                                                                          |
| Socket unit and bridge | `apps`, user systemd                       | `app-NAME.socket` listens on `127.0.0.1:81NN`. `app-NAME-bridge.service` runs `systemd-socket-proxyd` and exits when idle.    |
| nginx                  | root, system service                       | Public TLS, vhosts, the waking page.                                                                                          |

**Why the helper is a daemon and not two sudo-gated shell scripts.** The scripts would have to parse and splice nginx config as root shell. The helper instead receives only a validated name/port table, renders from a template compiled into itself, and checks the caller's uid with `SO_PEERCRED`. That is a smaller, more auditable root surface than shell plus sudoers.

**Why `platformd` is not containerized.** It would need the systemd or Podman socket mounted into the process that is supposed to supervise it. That adds attack surface for no gain (ADR-013).

**Trust levels.** Three, from most to least trusted: root (helper, nginx, systemd); the `apps` uid (`platformd` and all workloads, which share it through rootless user namespaces); the internet, which reaches only nginx.

**Threat-model boundary.** Workloads run as untrusted code in rootless containers. The container boundary is the primary defense: no host path is implicitly mounted, no Podman or systemd socket is exposed inside a container, and the helper accepts only validated name/port tables. But workloads share the unix uid `apps` with `platformd`. A container escape that yields host code execution lands as `apps`. From there it can read `platformd`'s state and config and other workloads' env files, and, if O-2 finds host loopback reachable from containers, call the API. So the runtime defends against buggy workloads and against escalation to root. It does not claim uid isolation from a motivated attacker with host code execution. That is a deliberate v1 boundary. O-10 tracks separating `platformd`'s uid from the workloads'.

## 4. How a request wakes a workload

### 4.1 The core trick

Every workload has a socket unit listening on `127.0.0.1:81NN`. systemd holds it open through stop, start, crash and redeploy. A connection therefore succeeds instantly, whether or not the container is running. systemd starts the bridge on the first connection, and the bridge forwards to the container on 91NN. When traffic stops, the bridge exits and takes the container with it. The socket keeps listening. systemd is the idle sweeper, so there is no custom sweeper daemon.

```text
visitor -> nginx -> 127.0.0.1:81NN -> bridge -> container 127.0.0.1:91NN
                    systemd socket    starts on   starts with the bridge,
                    always listening  first conn  stops with the bridge
```

### 4.2 Request flow

**Warm path** (container already listening):

1. The visitor requests `app.example.com`. nginx connects to `127.0.0.1:81NN`.
2. The kernel accepts at once, because systemd holds the socket.
3. If the bridge is not running, systemd starts it and hands it the listening socket (`Accept=no`). The bridge `Wants=` the container, so the container starts too.
4. The bridge connects to `127.0.0.1:91NN` and copies bytes in both directions.
5. The response flows back through the bridge and nginx.

**Cold path** (the container is not listening yet at step 4):

1. The bridge's connect to 91NN is refused, so the bridge closes the client connection.
2. nginx sees a failed upstream and returns 502. `error_page` turns 502 and 504 into a 503 with `Retry-After: 2` and serves the static waking page.
3. The page polls with backoff from 300 ms to 2 s. It reloads on the first 2xx and shows an unavailable message after 60 s.
4. Meanwhile the container finishes starting and listens on 91NN. The next poll goes through as in the warm path.

### 4.3 Scale to zero

1. No connection for `idle_timeout`: `systemd-socket-proxyd` exits (`--exit-idle-time`).
2. The bridge goes inactive, and `BindsTo=` stops the container.
3. The socket unit keeps listening. The next connection starts the cycle again.

The bridge pulls in the container with `Wants=`, and the container is `BindsTo=` the bridge. `PartOf=` would not work here: it propagates explicit stop and restart jobs, not a unit exiting on its own.

### 4.3.1 Service sleep

Services are dependency-aware rather than socket-aware. A service has no
socket or bridge; the reconciler stops it after `idle_timeout` once every direct
dependent is no longer `running` or `waking`. A dependent's existing
`Wants=app-NAME.service` edge starts the service again when that dependent
starts, so a web wake also wakes its database. A direct connection to a
sleeping service does not wake it. A stop issued by the sleep controller is
recorded as `asleep`; an operator stop remains `stopped`.

**Measured on systemd 257: the idle timer only arms once a connection has been accepted.** A bridge that has never carried a connection runs indefinitely. Measured directly with a dedicated socket unit:

```text
bridge started, no connection   -> still active at t=30s with --exit-idle-time=8
one connection, then silence    -> inactive at t=10s with --exit-idle-time=8
```

This is harmless in practice: a bridge that never served a connection was pulled in by a connection that failed to proxy, and its container is already stopped by `BindsTo=` when the bridge is a fresh start. The leak it does expose is a bridge that served exactly one connection and then watches a container that has since died; that case still exits on the timer. Implementations that must guarantee an idle exit regardless can add a timer unit per workload, but v1 does not, because the socket never stops listening and the container is the only thing that costs memory.

### 4.4 Cold start rules

- **Fail fast.** The bridge does not hold a client while the container boots. Nothing is held open, and nginx's own timeouts never come into play (ADR-016). The exact refuse-and-close behavior is confirmed on systemd 257 under O-4.
- **Budget.** Each workload has a `cold_start_budget` of 5–50 s. The deploy warm-up must see a 2xx within it (§8 step 13), and A1 measures it per profile. The 50 s cap means a workload that meets its budget is up before the waking page's 60 s give-up (ADR-025).
- **Real errors pass through.** Upstream 5xx responses from a running workload reach the visitor unchanged, because `proxy_intercept_errors` is off.

## 5. Names, ports, paths, units

Names match `^[a-z][a-z0-9-]{1,30}[a-z0-9]$` and are unique. A name owns one port for life (V4).

| Port             | Use                                                                                             |
| ---------------- | ----------------------------------------------------------------------------------------------- |
| 8100–8199 (81NN) | Workload socket on `127.0.0.1`. nginx proxies here.                                             |
| 9100–9199 (91NN) | Container port (81NN + 1000), published as `127.0.0.1:91NN:91NN`. The bridge and probes use it. |
| 8200             | `platformd` API and dashboard.                                                                  |
| 8081             | nginx bootstrap block, serves `/_platform/gen`.                                                 |

| Artifact                       | Path                                                                                      |
| ------------------------------ | ----------------------------------------------------------------------------------------- |
| Quadlet                        | `~apps/.config/containers/systemd/app-NAME.container`                                     |
| Socket and bridge              | `~apps/.config/systemd/user/app-NAME.socket` and `app-NAME-bridge.service`                |
| Env file                       | `~apps/.config/apps/NAME.env` (0600, hand-provisioned, never in the spec)                      |
| Last-good units                | `~apps/.local/state/platformd/lastgood/NAME/`                                             |
| `platformd` config             | `~apps/.config/platformd/config.toml`                                                     |
| `platformd` state              | `~apps/.local/state/platformd/state.bin`, `ports.tbl`, `lock`                             |
| Routes tables                  | `/var/lib/platform/routes/GEN.tbl` (directory owned by `apps`)                            |
| Helper socket                  | `/run/platform/nginx.sock`                                                               |
| nginx live and candidate trees | `/etc/nginx/platform/active` and `/etc/nginx/platform/candidate` (directories)            |
| Web roots                      | `/var/www/waking/` (root-owned); `/var/www/snapshot/status.json` (written by `platformd`) |

Unit shapes, rendered by `platformd` with a do-not-edit header and the spec revision. systemd does not allow trailing comments, so the notes below sit on their own lines.

```ini
# app-NAME.socket
[Socket]
ListenStream=127.0.0.1:81NN
Accept=no
Service=app-NAME-bridge.service

# app-NAME-bridge.service
[Unit]
Wants=app-NAME.service
[Service]
ExecStart=/usr/lib/systemd/systemd-socket-proxyd --exit-idle-time=IDLE 127.0.0.1:91NN

# app-NAME.container (quadlet, abridged)
[Unit]
BindsTo=app-NAME-bridge.service
After=app-NAME-bridge.service
# StartLimit* and Restart* are proposed in v3.5 (verify under O-3)
StartLimitIntervalSec=300
StartLimitBurst=3
[Container]
Image=IMAGE@sha256:HEX
PublishPort=127.0.0.1:91NN:91NN
EnvironmentFile=%h/.config/apps/NAME.env
[Service]
MemoryMax=MEM
CPUQuota=CPU
Restart=on-failure
RestartSec=2
```

**Why a restart policy.** The `failed` state means 3 unexpected exits in 5 minutes (§7.4), which presupposes something restarts the container. Without `Restart=`, a container that crashes while the bridge stays up would never come back. An idle exit is a stop job from `BindsTo=`, not a failure, so `Restart=on-failure` does not fire on it.

## 6. Desired state

`apps.yaml` lives in the deployment repo:

```yaml
apps:
  - name: go-hello
    profile: go
    image: ghcr.io/helmyl/go-hello@sha256:<64 hex>
    port: 8101
    mem: 64MiB # becomes MemoryMax
    cpu: 0.25 # becomes CPUQuota
    idle_timeout: 10m
    cold_start_budget: 15s
    health_path: /healthz
    env: { APP_MODE: prod }
    env_file: go-hello.env
    volumes: [data:/var/lib/app]
    backup: { hour: 3, keep: 7 }
```

The whole file is validated before anything changes. There are two kinds of failure:

- **Structural:** the write is rejected and nothing is touched.
- **Readiness:** the write is accepted, and the workload deploys as `unconfigured` with no route until the missing piece appears (V12, ADR-022).

| Rule | Check                                                                                                              | On failure |
| ---- | ------------------------------------------------------------------------------------------------------------------ | ---------- |
| V1   | name matches the pattern and is unique                                                                             | structural |
| V2   | image pinned by digest                                                                                             | structural |
| V3   | port in 8100–8199 and unique                                                                                       | structural |
| V4   | a name's port matches `ports.tbl` if present; a port in `ports.tbl` belongs to its recorded name and is not reused | structural |
| V5   | profile is one of go, rust, bun, node, python, elixir, jvm                                                         | structural |
| V6   | mem at or above the floor: go and rust 64 MiB; bun, node, python 128 MiB; elixir 256 MiB; jvm 512 MiB              | structural |
| V7   | sum of (mem + 32 MiB) across workloads is at most `budget_limit` (1.5 GiB)                                         | structural |
| V8   | `idle_timeout` 1m to 24h; `cold_start_budget` 5s to 50s; cpu > 0 and ≤ 4                                           | structural |
| V9   | `health_path` starts with a slash and is ≤ 128 bytes                                                               | structural |
| V10  | no plaintext env key matches token, secret, key, or pass (any case)                                                | structural |
| V11  | volumes are named; container path is absolute and not under `/run`                                                 | structural |
| V12  | `env_file` is NAME.env, exists, and is mode 0600                                                                   | readiness  |
| V13  | unknown keys rejected; file ≤ 64 KiB; ≤ 24 workloads                                                               | structural |
| V14  | `backup.hour` in 0–23; `keep` ≥ 1                                                                                  | structural |

### 6.1 Memory budget

Committed budget is the sum of (mem + 32 MiB) over all workloads, admitted only up to `budget_limit`. The 32 MiB covers conmon (2.1 MiB measured), the bridge and rootless network overhead, which under `pasta` is 23.1 MiB measured; O-9 closed at 32 MiB rather than the 8 MiB this revision originally estimated. The 24-workload cap therefore binds only above the 64 MiB profile floor: at that floor the budget admits 16 workloads (1.5 GiB ÷ 96 MiB), and the cap applies to larger profiles still within budget. Used memory is the sum of `memory.current` across running workloads.

### 6.2 Port ownership for life

`ports.tbl` is an append-only file mapping name to port. `platformd` owns it, and nothing garbage-collects it. When the applier accepts a spec write, it appends any newly seen `(name, port)` pairs. V4 then enforces the promise from §5 across writes, not just within one: if a name was ever assigned a port, only that port is valid for it, and if a port was ever assigned, only that name can have it (A12).

Two consequences. First, only 100 ports exist, so at most 100 names can ever be assigned unless ports are reclaimed. Second, reclaiming is an explicit, auditable act: an operator removes the line from `ports.tbl` by hand and saves the spec.

### 6.3 Unconfigured workloads

If V12 fails, the workload is still in the spec. Its units and socket are installed, but no bridge starts and no route is added, so no traffic reaches it and no container runs. The dashboard shows it as `unconfigured`, with the missing env file named on its card.

When the env file appears with mode 0600, the next tick (or `/api/apps/NAME/retry`) promotes the workload to `asleep` and adds its route. A spec edit that fixes another workload's env file unblocks this one on the same tick (A13).
