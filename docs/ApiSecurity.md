# Platform API, Security & Observability Design

Scope: `platformd` control plane API + dashboard, security/threat model, GitOps secrets handling, observability integration, nginx cold-start UX, and failure playbook. Control-plane core and runtime data plane are owned by sibling designs; this document defines the interfaces between them.

---

## 1. HTTP API — platformd

**Transport**: HTTP/1.1 on `127.0.0.1:8200`, bound explicitly to loopback (`net.Listen("tcp", "127.0.0.1:8200")`). Never bound to `0.0.0.0`; never proxied by nginx. The dashboard is served from the same listener (see §2) but machine clients use `/api/*`.

**Auth**: `Authorization: Bearer <token>` on every `/api/*` route except `GET /api/healthz` and `GET /metrics` (both loopback-only, and metrics is scraped by Alloy locally).

| Method | Path | Purpose |
|---|---|---|
| GET | `/api/apps` | Registry snapshot: every app with state, RAM, idle, last sync |
| GET | `/api/apps/{name}` | One app, same shape + recent events |
| POST | `/api/apps/{name}/start` | Force start (cancel idle timer, wake container) |
| POST | `/api/apps/{name}/stop` | Force stop (scale to zero immediately) |
| POST | `/api/sync` | Trigger GitOps pull+apply now (single-flight; concurrent calls coalesce and return the in-flight sync) |
| GET | `/api/healthz` | Liveness of platformd itself |
| GET | `/metrics` | Prometheus text format (§5) |

### Response shapes

```jsonc
// GET /api/apps
{
  "synced_at": "2026-11-14T09:12:03Z",
  "git_commit": "a1b2c3d",
  "git_commit_at": "2026-11-14T08:55:41Z",
  "last_sync_ok": true,
  "memory_budget_bytes": 1610612736,
  "memory_used_bytes": 412316860,
  "apps": [ { /* AppStatus, below */ } ]
}

// AppStatus
{
  "name": "resume",
  "image": "ghcr.io/helmyl/resume@sha256:…",
  "state": "running" | "asleep" | "failed" | "deploying" | "rolled-back",
  "port": 8101,
  "mem_max_bytes": 67108864,        // MemoryMax from spec
  "mem_current_bytes": 41231686,    // systemd MemoryCurrent, null while asleep
  "idle_since": "2026-11-14T09:02:41Z" | null,
  "last_health_ok": "2026-11-14T09:12:02Z" | null,
  "restarts": 0,
  "cold_start_ms_last": 2140 | null
}
```

---

## 2. Dashboard (admin frontend)

The dashboard is **server-rendered static assets served by platformd itself**
from the same loopback listener — no separate frontend process, no CDN. It is
reached via an SSH tunnel (or a WireGuard/netbird address), never proxied by
nginx; public visitors never see it.

**Stack**: plain TypeScript + a tiny reactive renderer
(`lit`-style web components or preact, ~10 kB) — no build framework, no SSR
framework. The platform's whole pitch is zero ceremony; the admin UI should be
shippable as a handful of static files embedded in the binary via
`include_dir!`, gzip-precompressed at build time.

**Pages** (mirror the Figma boards in section `App:`):

| Route | Figma board | Contents |
|---|---|---|
| `/app` | Admin desktop/tablet/390 | app cards (state, RAM, idle, wake activity), events feed, budget bar, Sleep/Wake all, maintenance |
| `/app/apps/{name}` | Drawer: app metrics | per-app 24h cold-start bars, RAM line, event filter |
| `/app/settings` | Settings | tokens, budget, access & mirror, notifications, maintenance window |
| `/app/backups` | Backups | volume cards, last snapshot, restore commands |
| `/app/first-run` | First run: setup | passkey register → budget confirm → zone check |
| `/login` | Login | headless dev-token entry (only page reachable unauthenticated) |

**Data flow**: polling only. `GET /api/apps` every 5 s while the tab is
visible (`document.visibilityState`), pause when hidden. No websockets — the
state model is 2-min GitOps ticks plus socket-activation events, polling is
simpler and honest about freshness. Mutations (`start`/`stop`/`sync`) are
optimistic with per-card spinner + undo toast where the Figma spec has one
(undo sleep-all).

**State → UI mapping**: `AppStatus.state` renders the card states designed in
Figma (`RUNNING`/`ASLEEP`/`FAILED`/`DEPLOYING`/`ROLLED-BACK` pills,
budget-critical dashboard at `memory_used_bytes ≥ 0.95 × memory_budget_bytes`).

**Auth in the browser**: Bearer token in an HttpOnly cookie set by
`/login` (POST dev token → `platformd` verifies against its token file);
`SameSite=Strict`, `Secure` when not loopback. No JS-side token storage.

The public marketing site (landing, status page, docs) is **not** part of
platformd — it is separately hosted static content (see repo README).
