# ADR: crate boundaries

Status: accepted 2026-11-28. Supersedes nothing; `docs/ArchitectureReview.md` is the evidence.

## Decision

The workspace keeps **three binaries' worth of crates, split by who may do what**, not by
layer names:

| Crate | May | May not | Why it is separate |
|---|---|---|---|
| `platform-core` | parse, validate, model, encode HPL/1 | touch the filesystem, spawn anything, read env | two processes consume it (`platform-control`, `platform-helper`); it is the only code testable with no node |
| `platform-runtime` (new) | systemd units, podman paths, nginx routes, git, ports table, snapshots | serve HTTP, render HTML, know about sessions | every bug of the last week lived here, and it is exactly the part that cannot be tested without the node — so it gets faked behind `Activation`, not mixed with handlers |
| `platform-control` | HTTP, auth, handlers, views, templates, daemon loop | write unit files or spawn `systemctl` directly | the surface is replaceable; a second frontend must be possible |
| `platform-helper` | nginx writes + reload, HPL/1 server | anything else | separate process, separate privilege |

The rule is one sentence: **a crate boundary exists only when it separates a different
privilege or a different process.** The old `platformd` crate failed that test — it contained
the daemon, the runtime and the web app — which is why it felt arbitrary. It is now
`platform-control`, and the binary keeps the name `platformd`.

## What changes, concretely

Phase 1 (this pass):
1. `platform-core` loses `Ports` and `EnvFiles` I/O (moved to `platform-runtime`). It becomes
   pure: after the move, no `std::fs`, `std::process` or `std::os::unix` import remains, and an
   architecture test asserts that.
2. A new `platform-runtime` crate takes `config`, `units`, `install`, `routes`, `helper` (the
   HPL client), `git`, `repo`, `preflight`, `metrics`, `snapshot`, `activation` +
   `activation_heal` + `service_status`.
3. `platform-control` keeps `main`, `transport`, `handler`, `views`, `auth`, `context`, `state`,
   `store`, `reconcile`, `history`, `backup`, `guidance`, `appform`.
4. Cycles removed: `UnitStatus` and its rules moved to `platform-core`;
   `lock_state()` moved to `store` (the only writer). `state` now imports nothing from
   `platform-control`.

Phase 2 (landed, `f58138d`):
5. `Activation` is a trait in `platform-runtime` with a `Systemd` impl and a `Recording` fake.
   `Systemd` owns 14 of the 16 `systemctl` spawns (metrics keeps one read);
   `platform-control` owns none. The deployment ordering (arm-then-start, stop-then-disarm) is
   encoded once in `activation_heal::control_deployment`, called by both the reconciler and
   the console handler, and covered by six tests with no systemd in the loop.

## Rejected alternatives

- **Keep three crates and fix modules only.** Rejected: the architecture test already shows
  module rules do not constrain `reconcile`/`state`/`units`; without a crate edge the compiler
  will not enforce the seam either.
- **One crate per concept** (`platform-workloads`, `platform-git`, `platform-nginx`, …).
  Rejected: 9 crates for 15k lines, each boundary needing a manifest, and most of them change
  together. That is the same arbitrariness with more `Cargo.toml`.
- **Fold `platform-helper` back in.** Rejected: it is the only genuinely separate privilege
  (nginx writes + reload) and its own process.

## Consequence

`platform-control` stops being able to write unit files. Every place that does today either moves to
`platform-runtime` or calls the `Activation` trait. That is a real compile error, which is the
point: the boundary is enforced, not documented.

Cost accepted: ~107 `platform_core::` references in `platform-control/src` and 59 in tests change
import paths; 106 `platform_control::` test references change when modules move. Mechanical, one pass,
no behaviour change.
