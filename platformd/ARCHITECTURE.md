# platformd architecture

Three crates, one process for the console, one for the privileged writer.

```
platformd      the daemon and the console: HTTP, auth, reconcile, effects
   ├── lib + bin `platformd`
   └── src/runtime/   the node's system surface (systemd, podman, git, nginx, state)
platform-nginx the root writer: renders and publishes nginx vhosts (bin `platform-nginx`)
platform-domain the pure model: value types, spec parse, validation, rendering, HPL/1
```

`platform-nginx` links only `platform-domain`; `platformd` links both. The domain
crate may not touch the machine, and a test enforces it.

## Layers inside `platformd`

A module may import only from layers below it; `tests/architecture.rs` fails the
build if that breaks.

```
handler     request logic: auth flows, apps CRUD, users, audit, backups, routing
   │
transport   Request/Response, socket loop; takes a `Router` fn, never names handler
   │
context     Api (config + home + auth state + store) and Session, and its accessors
   │
views       view models the JSON API serialises; never names Request
```

`effects/` and `adapters/` sit alongside, not inside the arrow:

- `effects/` declares capabilities as traits only (`Snapshots`, and `Activation`
  in `runtime/activation/port.rs`). No `std::fs`, no `std::process`.
- `adapters/` implements them and is the only layer request code may not reach.
  Today it holds the podman volume export.

Everything else is a domain module any layer may use: `auth`, `appform`, `backup`,
`guidance`, `history`, `images`, `presets`, `reconcile`, `registry`, `urls`, and
under `runtime/`: `config`, `spec`, `units`, `install`, `ports`, `routes`, `repo`,
`git`, `envfiles`, `registry_auth`, `snapshot`, `metrics`, `logs`, `preflight`,
`helper`, `activation`, `workloads`.

## The boundaries that are enforced

| Rule | Test |
|---|---|
| One answer per question (next-step hints live only in `guidance`) | review |
| External binaries resolved, never assumed (`runtime::preflight::resolve`) | review |
| Request code never spawns, writes, or listens | `handlers_and_views_never_touch_the_machine` |
| Request code never names a path or sees the node root | `request_code_never_names_a_path` |
| `effects` declares capabilities, never implements them | `effects_declare_only_traits` |
| Backups call the `Snapshots` effect instead of spawning podman | `backup_delegates_its_effect` |
| `platform-domain` stays pure | `platform_domain_stays_pure` |
| Layers have no cycle, and every module is registered | `the_layering_has_no_cycle`, `every_top_level_module_is_registered` |

## Lifecycle ordering

A `links` entry is an ordering edge, not only an environment variable: the target
starts first and stops last. Three layers enforce it, and each is tested:

1. `deployment::start_order` / `stop_order` — a topological sort over `links`
   (ties keep the spec order). Used by `control_deployment`, `heal` and `activate`.
2. The rendered units carry `After=app-<link>.service` and `Wants=...`, so any
   transaction systemd builds itself — a raw `systemctl stop deployment-*.target`,
   a boot, a target restart — is ordered too. Quadlet preserves the `[Unit]` block.
3. On stop the daemon disarms every socket **before** anything goes down. A
   listening socket would restart the application the moment traffic arrived,
   against a database that is already stopped.

A link cycle is rejected at validation (V18): `After=` in both directions is an
ordering cycle systemd refuses to run.

`GET /api/trace` returns the last 20 business operations — a deploy, a stop, a
reconcile tick — with their phases in milliseconds, newest first.

## Where to add things

| Change | Files |
|---|---|
| A new API endpoint | `handler/` — never in `transport` |
| A new screen | a route in `handler/` plus the React app in `console/`; the server serves `assets::index()` |
| A new lifecycle state | `runtime/workloads/lifecycle.rs` + `guidance.rs` + `console/` badge |
| A new config knob | `runtime/config.rs` (`Paths`/`Config`) + `platformd.toml.example` |
| A new external tool | `runtime/preflight.rs` (`TOOLS`) — the daemon refuses to start without it |
| A new unit directive | `runtime/units/mod.rs` + a `tests/units.rs` contract assertion |
| A new machine operation | an `effects` trait + an `adapters` implementation |

## Tests

Pure functions test inline in `src/` (`#[cfg(test)] mod tests`); anything that
needs a temp dir, a socket, or a unit file tests in `tests/`. Two guards keep that
line honest: `no_fs_in_inline_tests` rejects `temp_dir`, `std::fs::`,
`Command::new`, `TcpListener`, `include_str!`, and `CARGO_MANIFEST_DIR` after the
first `#[cfg(test)]`, and `inline_tests_stay_small` caps an inline block at 40 %
of its file and 130 lines.

## Concurrency

`Api::auth` is a single `RwLock<AuthState>`: auth reads take the shared lock, and
only a first-time CSRF mint or a mutation takes it exclusively. State files are
written per component by revision, outside that lock. Observation of the node is
one `systemctl show` per tick. `SCALING.md` records the resulting ceiling and the
invariants any change to it must preserve.

## Lints

The workspace enforces BeautifulRust lints with `-D warnings` in CI; see
`LINT-POLICY.md` for the table of what each one prevents, the documented
deviations, and the conventions a linter cannot check.
