# stupid

**S3 without the ceremony. Not that S3.**

A single-server app platform where apps sleep when idle and wake on the first
request. Runs on systemd socket activation + Podman (quadlet), driven by a
Rust control plane (`platformd`) that syncs an `apps.yaml` from git.

- Landing: https://stupid.helmyl.com
- Design file: Figma `unsaved-mwgmcuhp-9ixtgfzi` (see `docs/` audit references)

## Stack

systemd (socket units, user manager) · Podman/quadlet · systemd-socket-proxyd
(per-app bridge, owns idle exit) · nginx (vhost per app) · platformd (Rust
backend + embedded admin dashboard, JSON state file) · static public site.

## Repository layout

| Path                          | Contents                                                                           |
| ----------------------------- | ---------------------------------------------------------------------------------- |
| `platformd/crates/platform-core/` | Pure domain: value types, spec parse, validation, render. No I/O, test-guarded |
| `platformd/crates/platform-runtime/` | System seam: units, install, git, ports, snapshots, metrics, workloads, activation |
| `platformd/crates/platform-control/` | Console + daemon: HTTP, auth, views, templates, reconcile orchestration. The binary keeps the name `platformd` |
| `platformd/crates/platform-helper/` | Root helper: HPL/1 server, nginx config publish, peer-uid check |

### `platform-core` — pure domain, no I/O

| Module | Responsibility |
| ------ | -------------- |
| `name.rs`, `port.rs`, `declared_port.rs`, `host.rs` | Identity and network endpoints. Each validates on construction. |
| `image.rs`, `quantity.rs`, `profile.rs`, `kind.rs`, `deployment.rs` | Workload descriptors. Invalid values cannot exist downstream. |
| `app.rs` | The `App` record as declared in `apps.yaml`. |
| `spec.rs` | Strict YAML parse into `App`s (`deny_unknown_fields`). |
| `render.rs` | Renders `App`s back to YAML for commits. |
| `unit_status.rs` | Shared unit-state vocabulary. |
| `validation/rules.rs` | Per-app rules V5–V11, V14, one small function each. |
| `validation/validator.rs` | Cross-app rules V1/V3/V7/V13 through a `SpecValidator` accumulator. |
| `validation/violation.rs` | Typed violations; every message names the rule it enforces. |
| `hpl.rs` | Wire protocol. `Request::encode` / `Request::decode`, no free functions. |

### `platform-control` — console and daemon

| Module | Responsibility |
| ------ | -------------- |
| `handler/` | Route handlers: apps, wizard, deployments, users, registries, auth, API. |
| `views/` + `templates/` | Askama view models and server-rendered pages. |
| `reconcile/` | Tick orchestration, commands, reports. |
| `transport/` | Raw HTTP/1.1 request parsing and response writing. |
| `auth/` | Accounts, roles, argon2 hashing, sessions, CSRF tokens, login throttling, audit log. |
| `appform.rs` | Console form codec with typed per-field errors. |
| `form.rs` | Form-error vocabulary shared by all decoders. |
| `presets.rs` | Wizard backing-service presets. |
| `images.rs`, `registry.rs` | Tag-to-digest resolution against registries. |
| `backup.rs` | Volume export, gzip, retention pruning, due-time logic. |
| `history.rs` | Metrics history table for charts. |
| `guidance.rs` | Next-step hints per workload state. |
| `context.rs` | Shared daemon context. |
| `urls.rs` | Route constants. |

### `platform-runtime` — the system seam

| Module | Responsibility |
| ------ | -------------- |
| `workloads/` | Lifecycle, health, control, heal; unit status. |
| `units/` | Renders socket, bridge and quadlet units, including `env` and volumes. |
| `install.rs` | Writes units and last-good copies. |
| `activation/` | systemctl backend behind the `Activation` port. |
| `spec.rs` | Desired-state load with env-file readiness gating. |
| `config.rs` | `config.toml` schema and defaults. |
| `git.rs`, `repo.rs` | Clone/fetch/reset, commit, or a local file source. |
| `ports.rs` | Append-only name-to-port table, V4 enforcement. |
| `routes.rs` | Route table derived from the desired state. |
| `snapshot.rs` | Writes `status.json` atomically. |
| `metrics.rs` | Load, memory, nginx counters for the dashboard. |
| `logs.rs` | Recent journal lines per unit. |
| `envfiles.rs` | Owner-only env file read/write. |
| `registry_auth.rs` | Owner-only registry credentials (`auth.json`). |
| `helper.rs` | HPL/1 client. |
| `preflight.rs` | Startup environment checks. |

### `platform-helper` — root surface

| Module | Responsibility |
| ------ | -------------- |
| `nginx/routes.rs` | Candidate → validate → promote → reload, with rollback to the previous tree. |
| `nginx/mod.rs` | Renders server blocks and the waking page. |
| `nginx/bootstrap.rs` | The `/_platform/gen` bootstrap block. |
| `security.rs` | Peer-uid check (`SO_PEERCRED` on Linux, `getpeereid` on macOS). |
| `protocol.rs` | HPL/1 framing over the Unix socket. |

## Docs

| Doc | Scope |
| --- | ----- |
| [`docs/RUNTIME-DESIGN.md`](docs/RUNTIME-DESIGN.md) | Technical design: scope, units, apps.yaml, validation, budget, scale-to-zero. |
| [`docs/Deployments.md`](docs/Deployments.md) | Deployment model: targets, lifecycle, budget arithmetic. |
| [`docs/admin.md`](docs/admin.md) | The admin workflow: declare, watch, diagnose, unblock, retire, plus the console. |
| [`docs/open-items.md`](docs/open-items.md) | The §14 open items, measured on the target node, plus defects found by running it. |
| [`docs/tunnel.md`](docs/tunnel.md) | Public access: Cloudflare Tunnel, hostname scheme, forwarding headers, catch-all. |
| [`docs/DESIGN.md`](docs/DESIGN.md) | Console design system record: tokens, roles, components. |
| [`docs/ADR-001-crates.md`](docs/ADR-001-crates.md) | The crate-boundary decision and what landed. |
| [`docs/ArchitectureReview.md`](docs/ArchitectureReview.md) | Past structural review; program landed, kept for the reasoning. |

## Implementation status

443 tests, clippy-clean, `cargo fmt` clean.

| Area | State |
| ---- | ----- |
| `apps.yaml` parsing, V1–V14 as typed violations | done |
| `ports.tbl` port-for-life | done |
| Lifecycle: unconfigured/asleep/running/failed, atomic persistence | done |
| Unit rendering incl. `env` map, volumes, last-good copies | done |
| systemd activation (`daemon-reload`, `enable --now`) | done, needs a host with systemd |
| Cold-start warm-up probe against `cold_start_budget` | done |
| `failed` state from real `NRestarts` | done, needs a host with systemd |
| Git sync with real commit SHAs, plus local-file mode | done |
| HPL/1 protocol end to end | done |
| nginx publish: candidate → `nginx -t` → promote → reload → rollback | done |
| Cold-path 502/504 → 503 + `Retry-After`, waking page | done |
| `/_platform/gen` bootstrap block | done |
| Peer-uid authorization on the helper socket | done |
| Admin flow: `GET /api/apps`, `GET /api/apps/NAME`, `POST /api/reconcile`, `POST /api/apps/NAME/retry`, server-rendered dashboard | done |
| Accounts: first-boot owner setup, login/logout, viewer/operator/owner roles, user administration | done |
| Sessions: server-side, HttpOnly, 7-day TTL, survive restart, pruned on boot | done |
| CSRF tokens on every form, logout included | done |
| Login throttling: 8 failures / 5 min locks the username | done |
| Audit log of sign-ins and every user change, browsable at `/admin/audit` | done |
| Shared console layout with nav, role-aware menu, sign-out | done |
| Self-service password change that revokes all sessions | done |
| Backups: daily export of named volumes, retention, console page, manual run | done |
| Last-good units: rollback cache with a Restore action, swept when a workload retires | done |
| Integration tests against real systemd, podman and nginx (opt-in, Linux-only) | done |
| `[dns] suffix` drives every hostname; no hardcoded domain anywhere | done |
| Catch-all `404` for unknown hosts (retires the Debian welcome page) | done |
| Status snapshot writer | done |
| Deployment wizard with presets and one-commit batch validation | done |
| Command palette, toasts, live field validation | done |
| Private registry credentials, verified before save | done |
| Per-workload recent-log viewer | done |

### Verified on the node

Run against `ngingung` (Debian 13, systemd 257.13, podman 5.4.2, nginx 1.26.3),
with a real quadlet container behind systemd socket activation:

| Behaviour | Result |
| --------- | ------ |
| Reconcile from git, commit SHA in the report | works |
| Cold request | `000` in 60 ms, nothing held fast |
| Cold path via nginx | `503` + `Retry-After: 2` + waking page |
| Warm request | `200` in 3 ms |
| Public path | `200`, app body |
| Scale to zero | socket stays `active`, bridge and container `inactive`, `Result=success` |
| Crash recovery | `kill -9` → restarted, `NRestarts=1` |
| Config-only commit | units re-rendered, running bridge restarted |
| Admin declares → diagnoses → unblocks → retires | full loop on the node |
| nginx publish | candidate validated, promoted, reloaded |

Four §14 open items are closed by measurement, and three defects that only
appear on real systemd are fixed with regression tests. See
[`docs/open-items.md`](docs/open-items.md).

O-9 is closed: per-workload overhead is now per-kind (web 16, service 8, job 4 MiB);
see [`docs/Deployments.md`](docs/Deployments.md). Still open: O-10 (separate uid
for `platformd`) remains a deferred decision.
