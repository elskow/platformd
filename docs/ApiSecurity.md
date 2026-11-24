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
  "image": "ghcr.io/helmyl/resume",
