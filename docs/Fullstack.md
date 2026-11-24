# Fullstack Architecture — stupid

How the platform is split end-to-end: what runs where, in which language, and
how the pieces talk. Control-plane core, runtime data plane, and API/security
details live in their sibling docs; this is the top-level map.

## 1. Processes & ownership

| Component | Language | Runs as | Reachable | Owns |
|---|---|---|---|---|
| **platformd** (API + admin dashboard + reconciler) | Rust | user service (`platformd.service`) | loopback `127.0.0.1:8200` only, via SSH tunnel/netbird | `/api/*`, embedded admin UI, reconcile loop, metrics |
| **Tenant apps** (paste-bin, notes-api, jvm-worker, …) | any (image-defined) | quadlet user services, socket-activated | `127.0.0.1:810x` → nginx vhost per app | their own request handling |
| **nginx** | C (system pkg) | system service | `:80/:443` public | TLS, vhost routing, cold-start bridging for visitors |
| **systemd user manager** | — | — | — | socket activation, MemoryMax/CPUQuota enforcement, idle timers |
| **Public site** (landing, status, docs) | static TS/MD → prebuilt | static files | `stupid.helmyl.com`, `/status` | marketing + trust surface, no backend |

## 2. Frontend is part of the platform, twice

1. **Admin dashboard** — server-rendered static assets **embedded in the
   platformd binary** (`include_dir!`, gzip-precompressed at build). Tiny TS +
   web-components/preact renderer, polling `GET /api/apps` every 5 s while the
   tab is visible. Routes mirror the Figma `App:` boards: `/app`,
   `/app/apps/{name}`, `/app/settings`, `/app/backups`, `/app/first-run`,
   `/login`. Auth = Bearer token exchanged for an HttpOnly cookie at `/login`.
   Details: ApiSecurity.md §2.
2. **Public site** — the landing/status/docs site is a separate static build
   (this repo or a sibling `stupid-site`), deployed as plain files. It shows
   live-truth stats (wake time, apps running) sourced from a *published*,
   redacted snapshot endpoint — public read, no admin data.

## 3. Request lifecycle (visitor)

```
visitor → nginx (vhost <app>.helmyl.com)
  → container running?  → proxy to 127.0.0.1:810x
  → asleep?             → hold connection, systemd socket-activation starts
                          the app, platformd gates on /healthz, then proxy.
                          Visitor sees the "waking up" interstitial if hold
                          exceeds ~400 ms (designed UX: 16:650).
  → failed?             → friendly fallback page (20:915) + owner ping.
```

## 4. Control lifecycle (admin)

```
admin edits apps.yaml in portfolio-infra repo
  → git push → platformd pull (2-min tick or POST /api/sync)
  → render units + vhosts → validate (all-or-nothing, budget Σ ≤ 1.5 GB)
  → daemon-reload → restart-changed → prune → nginx test/swap/reload
  → dashboard reflects new state within 5 s poll
```

## 5. Language boundaries (Rust fullstack)

- **Backend**: Rust workspace (`crates/{platformd,spec,gitops,render,systemd,nginx,reconcile,journal}`).
- **Admin frontend**: TypeScript, no framework, built with `esbuild` at
  platformd's build time and embedded. Rust never renders HTML at runtime —
  static assets only.
- **Public frontend**: TypeScript/Markdown → prebuilt static output; zero
  runtime server involvement.
- The only runtime HTTP surface is platformd's, loopback-only.

## 6. What is intentionally NOT in scope

- No multi-node orchestration, no external database, no message bus.
- No JS beyond the admin dashboard and the static site's sprinkles
  (sparklines are inline SVG, generated at build or polled from `/metrics`).
