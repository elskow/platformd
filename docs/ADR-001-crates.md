# ADR: crate boundaries and names

Status: accepted 2026-11-28; amended 2026-12 (naming, and the rule that generates a boundary).
Supersedes nothing; `docs/ArchitectureReview.md` is the evidence.

## Decision

The workspace keeps **three binaries' worth of crates, split by who may do what**, not by
layer names:

| Crate | May | May not | Why it is separate |
|---|---|---|---|
| `platform-domain` | parse, validate, model, encode HPL/1 | touch the filesystem, spawn anything, read env | two processes consume it (`platformd`, `platform-nginx`); it is the only code testable with no node |
| `platformd` | HTTP, auth, handlers, views, templates, daemon loop | write unit files or spawn `systemctl` directly | the surface is replaceable; a second frontend must be possible |
| `platform-nginx` | nginx writes + reload, HPL/1 server | anything else | separate process, separate privilege |

**What earns a boundary.** A crate (or a test-enforced module wall) earns itself only when it
satisfies one of:

1. **A different privilege or process** — `platform-nginx`. Non-negotiable.
2. **Two or more independent consumers** — `platform-domain` (the daemon and the nginx writer).
3. **A "may not" that fails a build or a test** — the purity test for `platform-domain`; the
   `effects` wall described in `SCALING.md`.
4. **A different release cadence** — none of these; nothing is published.

`platform-runtime` was the one crate that failed this test: same process, same privilege, one
consumer, versioned together. It has since been folded into `platformd::runtime` (Phase 3
below), which leaves three crates — exactly the number the rule can justify.

### The path boundary (2026-12)

`Api` no longer hands request code the ability to *name* a file. A handler asks for
`api.accounts_path()`, `api.backups_root()`, `api.repo()` or `api.install_dirs()`;
it may not write `api.home.join(...)` or read `api.config.paths` itself. Before this
there were 38 such sites across `handler/`, so any handler could address any file
and bypass the store, the audit log or the 0600 mode on the state files.

`request_code_never_names_a_path` in `tests/architecture.rs` enforces it: no
`api.home` and no `api.config.paths` anywhere in `handler/` or `views/`. Operations
that need the root take a handle instead — `Reconcile::for_api(api)` for the
reconciler, `reconcile::spawn(api)` for the detached tick — so the root is cloned
inside the module that needs it, not handed to request code. The field stays public
because integration tests build their fixtures from it.

This is a capability boundary, not a permission system: `Api` still owns the root,
but the set of things request code can do with it is now enumerable.

## What changes, concretely

The phases below are chronological. **Phase 3 supersedes the crate split in
Phase 1** — read it for the current shape; Phase 1 records why the split was
attempted and Phase 3 records why one of the four crates did not survive its own
rule.



Phase 1 (this pass):
1. `platform-domain` (then `platform-core`) loses `Ports` and `EnvFiles` I/O (moved to `platform-runtime`). It becomes
   pure: after the move, no `std::fs`, `std::process` or `std::os::unix` import remains, and an
   architecture test asserts that.
2. A new `platform-runtime` crate takes `config`, `units`, `install`, `routes`, `helper` (the
   HPL client), `git`, `repo`, `preflight`, `metrics`, `snapshot`, `activation` +
   `activation_heal` + `service_status`.
3. `platformd` (then `platform-control`) keeps `main`, `transport`, `handler`, `views`, `auth`, `context`, `state`,
   `store`, `reconcile`, `history`, `backup`, `guidance`, `appform`.
4. Cycles removed: `UnitStatus` and its rules moved to `platform-domain`;
   `lock_state()` moved to `store` (the only writer). `state` now imports nothing from
   `platform-control`.

Phase 2 (landed, `f58138d`):
5. `Activation` is a trait in `platform-runtime` with a `Systemd` impl and a `Recording` fake.
   `Systemd` owns 14 of the 16 `systemctl` spawns (metrics keeps one read);
   `platformd` owns none. The deployment ordering (arm-then-start, stop-then-disarm) is
   encoded once in `activation_heal::control_deployment`, called by both the reconciler and
   the console handler, and covered by six tests with no systemd in the loop.

## Rejected alternatives

- **Keep three crates and fix modules only.** Rejected: the architecture test already shows
  module rules do not constrain `reconcile`/`state`/`units`; without a crate edge the compiler
  will not enforce the seam either.
- **One crate per concept** (`platform-workloads`, `platform-git`, `platform-nginx`, …).
  Rejected: 9 crates for 15k lines, each boundary needing a manifest, and most of them change
  together. That is the same arbitrariness with more `Cargo.toml`.
- **Fold `platform-nginx` back in.** Rejected: it is the only genuinely separate privilege
  (nginx writes + reload) and its own process.

## Naming (amended 2026-12)

Names describe the **responsibility**, never the relationship or the importance. `-core`,
`-helper`, `-common`, `-utils` and `-shared` are the same bad family: they say what a crate is
to *other* crates, so nothing stops them absorbing unrelated code.

| Was | Is | Why |
|---|---|---|
| `platform-core` | `platform-domain` | it is the model plus the rules that model must satisfy |
| `platform-control` | `platformd` | crate name = binary name; "control" was never a concept in the code |
| `platform-helper` | `platform-nginx` | its one job is rendering and publishing nginx vhosts as root |

`platform-runtime` keeps its name until the merge decision above lands; renaming a crate that is
slated to disappear only spends the churn twice.

The binary and the socket moved with it: `platform-helper` → `platform-nginx`,
`/run/platform/helper.sock` → `/run/platform/nginx.sock`. They are the deployment contract, so
the unit's `ExecStart` and any host reference must change in the same deploy; `docs/admin.md`
records the steps.

## Phase 3 (2026-12):
6. `platform-runtime` is gone. Its modules live at `platformd::runtime`, its tests at
   `platformd/tests`, and callers reach them as `crate::runtime::…` (the binary goes through
   `platformd::runtime::…`). Nothing about the effects changed; the `Activation` trait and its
   fake are where they were, one path segment deeper. What disappeared is the `pub` tax: a
   helper used by two modules is `pub(crate)` again, and moving it no longer needs a manifest
   edit. The architecture tests now scan `runtime/` with the same rules.

## Consequence

`platformd` stops being able to write unit files. Every place that does today either moves
behind `Activation` or is deleted. That is a real compile error, which is the
point: the boundary is enforced, not documented.

Cost accepted: ~107 `platform_domain::` references in `platformd/src` and 59 in tests change
import paths; 106 `platformd::` test references change when modules move. Mechanical, one pass,
no behaviour change.
