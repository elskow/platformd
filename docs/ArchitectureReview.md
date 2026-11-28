# Architecture review: what the codebase is, and why the separation is arbitrary

Measured on `f166571`, not remembered. Every number below comes from the tree.

## 1. The map

### Crates

| Crate | src lines | Files | What it actually is | Technical justification |
|---|---|---|---|---|
| `platform-core` | 1873 | 18 | spec parsing, validation, ports, names, quantities, HPL/1 wire types | **Partial.** Wants to be pure domain, but `ports.rs` and `spec.rs` read the filesystem, so it is domain + two I/O adapters. Cannot be reused by a second frontend or tested without a temp dir. |
| `platformd` | 8704 | 59 | HTTP server, sessions, auth, git, systemd, podman units, nginx routes, templates, metrics, history, backup, reconcile, admin | **None given.** One crate for five unrelated concerns. |
| `platform-helper` | 623 | 7 | privileged sidecar: nginx config writes + reload, HPL/1 server | **Real.** Separate process, separate lifecycle, narrow socket protocol. This is the only split with a written reason. |

Tests: 4510 lines across 18 files in `platformd/tests`, 2 in `platform-core/tests`, 1 in `platform-helper/tests`.

`platformd/src` holds **25 top-level modules**: `admin appform auth backup config context git guidance handler helper history install metrics preflight reconcile repo routes routes_paths snapshot state store transport units views`.

### What is actually enforced

`crates/platform-control/tests/architecture.rs` encodes exactly four ranks:

```
views = 0   context = 1   transport = 2   handler = 3
```

and three rules on top: no file over 500 lines, every `src/` entry declared in `lib.rs`, no upward edge among those four.

**21 of 25 modules are unranked, so the guard says nothing about them.** Everything the system actually does — `state`, `store`, `reconcile`, `install`, `units`, `routes`, `helper`, `git`, `repo` — is outside the guard. The guard covers the part that was already obvious.

### The real dependency graph

Edges extracted from `crate::` imports, excluding self-edges:

```mermaid
graph LR
  subgraph ranked["ranked by the guard"]
    views
    context
    transport
    handler
  end
  subgraph unranked["unranked, unguarded"]
    state
    store
    reconcile
    install
    units
    routes
    helper
    git
    repo
    snapshot
    backup
    metrics
    history
    guidance
    appform
    admin
  end

  transport --> context
  transport --> views
  context --> store
  context --> views

  handler --> state
  handler --> reconcile
  handler --> install
  handler --> repo
  handler --> admin
  handler --> views
  handler --> appform
  handler --> backup
  handler --> history
  handler --> metrics
  handler --> snapshot
  handler --> transport

  views --> state
  views --> auth
  views --> metrics
  views --> history
  views --> backup
  views --> config
  views --> guidance
  views --> appform

  store --> reconcile
  state --> reconcile
  reconcile --> state
  reconcile --> install
  reconcile --> units
  reconcile --> routes
  reconcile --> helper
  reconcile --> snapshot
  reconcile --> backup
  reconcile --> git
  install --> units
  helper --> routes
  admin --> reconcile
  admin --> helper
  admin --> guidance
  snapshot --> state
  guidance --> state
  history --> metrics
  repo --> git
```

The cycle is `state → reconcile → state`, with `store → reconcile` hanging off it. `reconcile/mod.rs` also owns `lock_state()`, which `store` takes — so **the infrastructure lock is owned by a feature module**, and a handler reaching for `store` depends on `reconcile` for its correctness.

### Where one concept lives

Deployment/workload state has **six homes**:

| Concern | File |
|---|---|
| Lifecycle enum and transitions | `state.rs` |
| What counts as healthy, what a card shows | `views/dashboard.rs` |
| Heal/activation | `reconcile/activation.rs`, `reconcile/activation_heal.rs` |
| Start/Stop | `handler/deployments.rs` |
| Unit rendering (`PartOf=`, `Requires=`) | `units/mod.rs` |
| Unit files on disk | `install.rs` |

One more concept, the app itself, has **two models**: `platform_core::App` (validated, typed) and `platform_control::appform::YamlApp` (a second YAML codec with its own `from_yaml`/`to_yaml_app`/`render_yaml`). Editing an app round-trips through both.

### How a write travels today

`handler/apps/write.rs::create` does all of this inside one closure:

```
parse form → Repo::open → repo.read() → parse_apps → duplicate check
→ write_commit (git commit) → audit record → reconcile_and_report
→ Reconcile::new(..).tick() → systemctl → nginx helper → render html
```

`Reconcile::new(...)` is constructed in **six places**: `main.rs` twice, `admin/mod.rs`, `handler/router.rs`, `handler/deployments.rs`, `reconcile/mod.rs` (a test helper). There is no single owner of the reconcile loop, so which code path last wrote `state.json` decides the answer.

`Api` is the god context: `api.config` is touched 31 times and `api.home` 28 times from outside `context.rs`. Since `home` grants every path and `config` grants the git URL, the systemd unit dir and the helper socket, **no handler is prevented from doing anything**. There is no capability boundary.

`systemctl` is spawned in 16 places; two live outside `activation.rs` (`metrics.rs`, `reconcile/service_status.rs`).

## 2. The judgment

You call it that because it is that. Eight findings, each with the evidence and the failure it already produced.

### 2.1 The split is by binary, not by boundary

`platformd` contains HTTP transport, auth, git, systemd, unit rendering, nginx, templates, metrics, history, backup. `platform-core` is the only seam, and it leaks the filesystem. `platform-helper` is the only crate with a reason you could put in an ADR.

Consequence: there is no crate you can depend on to get "the domain" without also getting the HTTP server, and no crate you can test without `home`. The three-crate shape is what you get from `cargo new` twice, not from a decision.

### 2.2 The layering guard encodes names, not a design

Four ranks, 21 unguarded modules, and the guard's own cycle rule cannot see `state ↔ reconcile` because neither is ranked. A rule that only constrains the modules that were already fine is decoration. The architecture test is why the codebase *looks* layered and is not.

### 2.3 The 500-line rule manufactured a module

`reconcile/activation_heal.rs` (45 lines) exists because `reconcile/mod.rs` hit 513 lines and the test failed. The split was chosen by a line counter, not by a boundary: heal still touches `state`, `activation`, `report` and `platform_core` exactly as it did inline. That is the clearest available proof that separation here is decided by rules of thumb.

### 2.4 State has no owner, and that already lost data

`reconcile` owns `lock_state()`; `store` uses it; the API writes `state.json` directly; the daemon tick holds an in-memory copy across a 30-second sleep and writes it at the end. The `stopped_deployments` flag was overwritten by the next tick — a real lost update, fixed yesterday by adding a field and a mutex, not by fixing ownership. The bug will come back the next time someone writes state from a handler.

### 2.5 Presentation is the de facto policy layer

`views/dashboard.rs` decides `is_healthy`, `is_idle`, and whether a deployment is `running`/`stopped`/`partial`. `views` imports `auth`, `backup`, `config`, `guidance`, `history`, `metrics`, `state`, `appform`. So "views sit below everything" is nominal: presentation computes permissions and health.

Consequence, twice in two days: the badge said `running` next to "1 of 2 running", then `stopped` next to "1 of 2 up". Both were fixed by editing the view, which is where the bug was able to exist.

### 2.6 A feature has no place to live, so it lands in five

Adding deployments touched `platform-core/src` (8 files), `platformd/src` (15), templates (3), tests (10): **38 files, 1189 insertions**. The follow-up fixes touched 7 files each, and the second one needed a core → reconcile → views → template → test sweep to keep one badge honest.

There is no "deployments" module. There are six modules that each hold a slice of the concept, and the slice boundaries were never chosen — they are where the file count split.

### 2.7 Error handling is per-file, so failures have no vocabulary

22 `Error` enums. `ActivationError`, `InstallError`, `StateError`, `TickError`, `HelperError`, `SnapshotError`, `RouteError`, `ConfigError`, `GitError`, `RepoError`, `EditError`, plus seven in `auth`. A caller cannot ask "is this retryable / does this need the operator / is this a bug" because there is no such distinction anywhere. `TickError` is the only aggregation point and it is a bag.

### 2.8 The concurrency model is accidental

Thread per connection, one global mutex, a 250 ms sleep loop doing tick and status on different cadences, and `Reconcile::new` built ad hoc per call site. Nothing serialises "an operator action" against "a tick that is halfway through". The Stop bug was exactly this class: an operator action and the tick racing over the same units.

## 3. Why it does not scale

Scale it in the direction that matters here — features and people, not nodes (single node is a stated design property):

| What you want | What the structure costs you |
|---|---|
| Add a capability (say, scheduled jobs) | No module owns it; you thread it through `kind`, `units`, `install`, `state`, `reconcile`, `views`, `handler`, template. ~6 layers. |
| Change a lifecycle rule | Six candidate homes; the compiler cannot tell you which one is authoritative. |
| Test the domain | `platform-core` needs a filesystem; everything else needs `home`, systemd and podman. The fast tests are 4510 lines of integration harness. |
| Add a second frontend (CLI, API v2) | Impossible: policy and formatting are fused in `views`, and the only API surface (`/api/apps`) reads a snapshot file. |
| Run two reconcilers or shard by workload | Impossible: one global lock, one `state.json`, ad-hoc construction. |
| Onboard a contributor | 25 modules with overlapping names (`routes` vs `routes_paths`, `helper` vs `handler`, `admin` vs `handler`, `snapshot` vs `snapshot/view`) and no doc that says which is which. |

The structure is not *wrong*; it is *unowned*. Nothing in it was decided against an alternative, so nothing in it can be defended when it starts to hurt.

## 4. What was decided

Accepted in `docs/ADR-001-crates.md`, all landed:

1. **One owner per concept.** Done: `platform-runtime::workloads` owns lifecycle, health, control and heal. `views` renders the computed status and owns no rules; `reconcile` orchestrates.
2. **State behind one store with one writer.** Done: `lock_state()` lives in `store`, `state` imports nothing from the daemon, and `UnitStatus` moved to `platform-core`.
3. **Crates by boundary, not by binary.** Done: `platform-core` pure (test-guarded), `platform-runtime` (systemd units, install, nginx routes, git, ports, snapshots, metrics, activation, workloads), `platformd` renamed to `platform-control` (HTTP, auth, views, templates, reconcile orchestration). The binary keeps the name `platformd`; the lib no longer stutters. The compiler enforces the seam.
4. **Activation behind one port.** Done: trait `Activation`, `Systemd` impl, `Recording` fake. The deployment ordering lives in `workloads::control`, called by both reconciler and handler.
5. **Delete the collision.** Done: `routes_paths` → `urls`; `snapshot/view` folded into `snapshot`; `admin` split into `reconcile::commands` + `handler::detail` + `runtime::logs` (dead `ports_in_use` deleted); `appform` merged into one YAML codec in `platform-core::render` with pre-commit validation, so the console can no longer commit a spec the reconciler would reject.

## 5. Honest limits of this review

- Single-node operation and `home`-relative paths are stated design properties (§2 of `docs/Design.md`), not defects.
- `platform-helper` and the HPL/1 socket are correctly separated; nothing here argues against them.
- Line counts are a proxy, not a metric of quality. They are used here only where the separation decision itself was line-count-driven.
- No benchmarks were run; "scales" in §3 means feature and contributor scale, which is what the complaint was about.

## 6. Rust idiom review (2026-11-29)

Second pass, per `rust-review` skill: application code (four binaries + libs, single node), edition 2021, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test --all-targets` all green at the end. Every mechanical finding below was fixed in the tree unless marked KEPT, with the reason. Pedantic lints that don't matter for this code were skipped per the skill §2.

### Fixed

- **Needless pass-by-value** (`clippy::needless_pass_by_value`): `git()`/`git_with_identity()`/`Repo::git()` took `Vec<&str>`; now `&[&str]` (`platform-runtime/src/git.rs`, `repo.rs`). `nginx/routes.rs:write()` took `PathBuf`; now `&Path`, which also deleted a `probe.clone()`. `handler/auth:render()` took `AuthForm`; now `&AuthForm`.
- **Glob re-exports** (skill §3, Idiom): `handler/apps/mod.rs` re-exported `page::*`/`write::*`; now the eight names the router uses.
- **Dead code**: uncalled `router.rs:unused()` deleted; stale duplicate unit-name module deleted earlier in the session.
- **Combinators over match-then-unwrap** (`clippy::map_unwrap_or`, skill §3): `is_active`/`is_executable` now `is_ok_and`; `Image::digest` now `map_or`; deployment test now `map_or_default`; `Default::default()` now `BTreeMap::new()`/`BTreeSet::new()` at three test sites.
- **Redundant closures** (`clippy::redundant_closure_for_method_calls`): `|s| s.to_string()` → `ToString::to_string` in `git.rs`.
- **Unused self** (`clippy::unused_self`): `EnvFiles::inspect_file` is now an associated function.
- **String building in loops** (`clippy::format_push_string`): the `%XX` encoder (`urls.rs`) and the SVG chart path builder (`views/dashboard.rs`) now `write!` into the buffer instead of allocating a `String` per byte/point.
- **Match simplifications** (`clippy::match_same_arms`, `clippy::unnested_or_patterns`): `version_of` collapsed three identical `"--version"` arms; `("GET", "/") | ("GET", "/dashboard")` nested.
- **Raw string hashes** (`clippy::needless_raw_string_hashes`): `bootstrap.rs` and the waking page use one `#` fewer.
- **Reborrows** (`clippy::needless_borrow`, default lint, broke `ci` under `-D warnings`): three `&mut state` → `&mut *state` in `reconcile/mod.rs` plus two unneeded `mut` on closures. Note clippy's machine suggestion (`state`) would have moved the borrow and broken later uses; `&mut *state` preserves the reborrow.
- **Stale probe-port test**: `warm_up_reports_the_probe_outcome` expected the probe on the YAML routing port (8101). `PublishPort` publishes `127.0.0.1:9101:9101` (`units/mod.rs:128`) and the `Activation` parameter is named `container_port`, so probing 9101 is correct and the expectation was stale from before the port split. Updated to 9101.

### Deliberately kept

- **`match_same_arms` in the decision tables** (`workloads/lifecycle.rs`, `validation/rules.rs`, `profile.rs`): merging arms with equal bodies would destroy the one-arm-per-case matrix layout. The repetition is the documentation.
- **`cast_*` in `metrics.rs`**: float/int casts in pixel and percentage math; precision loss is immaterial and checked conversions would obscure the arithmetic.
- **`similar_names` in `metrics.rs`**: `reading`/`writing`/`waiting` are the `/proc/diskstats` field names; renaming hurts domain clarity.
- **`format_push_string` in `transport/mod.rs`**: one tiny `String` per response header; the `write!` fix would need a second `Write` trait import next to `std::io::Write`, which is worse than the allocation.
- **`assert_is_empty` in tests**: the lint's suggestion (`assert_eq!(x, [] as [T; 0])`) is less readable than `assert!(x.is_empty())` for stability-table checks.
- **`missing_errors_doc` / `missing_panics_doc` / `must_use_candidate` (384 sites)**: the project writes comment-free code by convention, doc comments included; public error enums already carry `Display` + `std::error::Error`.
- **`needless_pass_by_value` on `run_daemon`/`serve`/`main` owners**: single move into a long-lived owner is optimal; borrowing would add lifetime noise for zero gain.

### Suggested lints config

Per skill §5: this tree has no `[lints]` table. Consider the BeautifulRust lints config (https://github.com/morganlinton/BeautifulRust). It would have caught mechanically: the `Vec<&str>`/`PathBuf`/owned-form arguments above, the `map(_).unwrap_or(false)` sites, and the per-byte/per-point `push_str(&format!(...))` allocations. Not installed here: `ci` runs clippy with `-D warnings`, so any table must be verified green against this tree first, including explicit allows for the KEPT list above.

### What's already good

- All four `unsafe` blocks carry `// SAFETY:` comments stating the invariant (signal handler, `chown`, `getsockopt`, `getpeereid`); there are no `unsafe fn`s.
- The port model is consistent end to end: YAML port routes, `PORT`/published port serves, and the probe target matches `PublishPort`.
- Default clippy is silent across all targets, and the test suite covers the lifecycle transition table arm by arm.
