# stupid

**S3 without the ceremony. Not that S3.**

A single-server app platform where apps sleep when idle and wake on the first
request. Runs on systemd socket activation + Podman (quadlet), driven by a
Rust control plane (`platformd`) that syncs an `apps.yaml` from git.

- Landing: https://stupid.helmyl.com
- Design file: Figma `unsaved-mwgmcuhp-9ixtgfzi` (see `docs/` audit references)

## Stack

systemd (socket units, user manager) · Podman/quadlet · nginx (vhost per app)
· platformd (Rust backend + embedded admin dashboard) · SQLite · static
public site · Prometheus metrics scraped locally.

## How it works

1. `apps.yaml` lives in a git repo (`portfolio-infra`), digest-pinned images,
   unique port per app in 8100–8199, memory per app, Σ MemoryMax ≤ 1.5 GB.
2. `platformd` pulls every 2 min (ff-only), renders quadlet `.container` +
   `.socket` units and nginx vhosts, validates the whole file (all-or-nothing),
   single `daemon-reload`, restarts only changed apps, prunes removed ones,
   nginx test → swap → reload, records the applied commit watermark.
3. Per-app systemd socket keeps listening while the container is asleep —
   socket activation *is* the start. An idle sweeper scales apps to zero.
4. The admin API is loopback-only (`127.0.0.1:8200`), Bearer-token, never
   proxied by nginx: `/api/apps`, start/stop, single-flight `/api/sync`,
   `/metrics`.

## Docs

| Doc | Scope |
|---|---|
| [`docs/ControlCore.md`](docs/ControlCore.md) | platformd: repo layout, reconciler loop, `apps.yaml` schema + validation rules |
| [`docs/RuntimePlane.md`](docs/RuntimePlane.md) | Scale-to-zero runtime: socket units, cold-start bridging, idle sweeper, resource limits |
| [`docs/ApiSecurity.md`](docs/ApiSecurity.md) | HTTP API shapes, auth/threat model, observability, dashboard frontend, failure playbook |
| [`docs/Fullstack.md`](docs/Fullstack.md) | Top-level map: processes, frontends (admin + public), request/control lifecycles, language boundaries |

## Status

Design phase. UI is fully designed in Figma (landing, admin desktop/tablet/390,
lifecycle states, modals); `platformd` is not implemented yet.
