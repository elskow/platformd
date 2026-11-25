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
| `platformd/crates/platform-core/`   | Domain types, validation rules, ports table, HPL/1 protocol                   |
| `platformd/crates/platformd/`       | Control plane daemon: reconcile loop, unit rendering, HTTP API, state         |
| `platformd/crates/platform-helper/` | Root helper: HPL/1 server, nginx config publish, peer-uid check               |
| `docs/Design.md`              | Technical design (v3.5 draft, truncated at §6.3)                                   |
| `docs/open-items.md`          | The §14 open items, measured on the target node, plus defects found by running it   |
| `docs/admin.md`               | The admin workflow: declare, watch, diagnose, unblock, retire, plus the console    |
| `docs/tunnel.md`              | Public access: Cloudflare Tunnel, hostname scheme, forwarding headers, catch-all   |

### `platform-core` — domain, no I/O beyond stat

| Module | Responsibility |
| ------ | -------------- |
| `name.rs`, `port.rs`, `image.rs`, `quantity.rs`, `profile.rs` | Value types. Each validates on construction, so invalid values cannot exist downstream. |
| `app.rs` | The `App` record as declared in `apps.yaml`. |
| `spec.rs` | Parses YAML, then resolves readiness by inspecting env files. |
| `validation/rules.rs` | Per-app rules V5–V11, V14, one small function each. |
| `validation/validator.rs` | Cross-app rules V1/V3/V7/V13 through a `SpecValidator` accumulator. |
| `validation/violation.rs` | Typed violations; every message names the rule it enforces. |
| `ports.rs` | Append-only name→port table, V4 enforcement. |
| `hpl.rs` | Wire protocol. `Request::encode` / `Request::decode`, no free functions. |

### `platformd` — control plane

| Module | Responsibility |
| ------ | -------------- |
| `reconcile/mod.rs` | One tick: source → load → ports → transitions → install → activate → warm up → publish routes → snapshot. |
| `reconcile/report.rs` | Tick outcome, rendered for logs. |
| `reconcile/activation.rs` | systemctl calls and the cold-start health probe (§4.4, §8 step 13). |
| `reconcile/service_status.rs` | Reads unit state and restart counts for `failed` detection (§7.4). |
| `state.rs` | Lifecycle machine with atomic persistence. |
| `units/mod.rs` | Renders socket, bridge and quadlet units, including `env` and volumes. |
| `install.rs` | Writes units and last-good copies. |
| `routes.rs` | Route table derived from the desired state. |
| `helper.rs` | HPL/1 client. |
| `git.rs` | Clone/fetch/reset, or a local file source. |
| `http/server.rs` | Request parsing and response writing. |
| `http/router.rs` | Route table and JSON payloads. |
| `api/dashboard.rs` | View model for the dashboard, rendered by askama from `templates/dashboard.html`. |
| `api/mod.rs` | Shared daemon context. |
| `backup.rs` | Volume export, gzip, retention pruning, due-time logic. |
| `auth/` | Accounts, roles, argon2 hashing, sessions, CSRF tokens, login throttling, audit log. |
| `http/auth.rs` | Login, setup, registration, logout, role gating. |
| `http/users.rs` | Owner-only user administration. |
| `snapshot.rs` | Writes `status.json` atomically. |

### `platform-helper` — root surface

| Module | Responsibility |
| ------ | -------------- |
| `nginx/routes.rs` | Candidate → validate → promote → reload, with rollback to the previous tree. |
| `nginx/mod.rs` | Renders server blocks and the waking page. |
| `nginx/bootstrap.rs` | The `/_platform/gen` bootstrap block. |
| `security.rs` | Peer-uid check (`SO_PEERCRED` on Linux, `getpeereid` on macOS). |
| `protocol.rs` | HPL/1 framing over the Unix socket. |

## Docs

| Doc                                | Scope                                                                                                                                                                                            |
| ---------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| [`docs/Design.md`](docs/Design.md) | Design: behavior (§1–6: scope, units, apps.yaml, validation V1–V14, memory budget, port ownership, unconfigured workloads). §7+ lost to truncation; see `platformd/` for the implemented contracts. |

## Implementation status

73 tests, clippy-clean, `cargo fmt` clean.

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

Still open: O-9 shows the 8 MiB per-workload overhead in §6.1 is too low under
`pasta` (23 MiB measured), which changes the budget arithmetic; O-10 (separate
uid for `platformd`) remains a deferred decision.
