# platformd architecture

Four layers, one arrow. A module may import only from layers below it, and
`crates/platformd/tests/architecture.rs` fails the build if that ever breaks.

```
handler     request logic: auth flows, apps CRUD, users, audit, backups, routing
   │
transport   Request/Response, socket loop; takes a `Router` fn, never names handler
   │
context     Api (config + home + auth state) and Session
   │
views       askama templates; imports state only, never Request
```

Everything outside the four is a domain module any layer may use:
`state`, `guidance`, `metrics`, `history`, `reconcile`, `units`, `install`,
`repo`, `git`, `auth`, `appform`, `preflight`, `backup`, `snapshot`, `routes`.

## Where to add things

| Change | Files |
|---|---|
| A new page | `views/<page>.rs` (template struct) + `templates/<page>.html` + a route arm in `handler/router.rs` |
| A new API endpoint | `handler/` (`api_item_routes`) — never in `transport` |
| A new lifecycle state | `state::Lifecycle` + `guidance::for_workload` + `.status-<state>` in `layout.html` |
| A new config knob | `config::Paths`/`Config` + `platformd.toml.example` |
| A new external tool | `preflight::TOOLS` — the daemon refuses to start without it |
| A new unit directive | `units::render` + a `tests/units.rs` contract assertion |

## Two rules that keep it honest

1. **One answer per question.** "What should the user do next?" lives only in
   `guidance`. The dashboard and the JSON API both call it; they cannot drift.
2. **External binaries are resolved, never assumed.** `preflight::resolve`
   searches `PATH` and `/usr/sbin`, `/sbin`, because a user session on Debian
   has no sbin and `Command::new("nginx")` is then a false negative.

## Tests

Pure functions test inline in `src/` (`#[cfg(test)] mod tests`); anything that
needs a temp dir, a socket, or a unit file tests in `tests/`.
