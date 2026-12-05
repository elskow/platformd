# Concurrency and scale

What this daemon can serve, where it stops, and what to change when it must go
further. Read this before making any of these decisions "more scalable"; most of
them are load-bearing for correctness, not just speed.

## The shape today

One process, one node, on an internal management plane. A few operators and a
handful of API clients. Load is spiky and small: page renders, JSON polls, and
occasional mutations. The state is a few JSON files on local disk.

That is the right design for the job. The notes below are about keeping the
concurrency model honest as request volume grows, not about turning this into a
distributed system.

## The auth lock is the serialisation point

`Api::auth` is a `RwLock<AuthState>` holding accounts, sessions, CSRF tokens, the
login limiter and the audit log. Every authenticated request consults it.

Two rules keep it from serialising the whole server:

1. **The read path never takes the write lock.** `handler::auth::session`
   looks up the session and its CSRF token under a read lock. All concurrent
   authenticated requests proceed in parallel.
2. **Minting is the only write on that path.** A session that has never held a
   CSRF token takes the write lock once, to create it; every later request for
   that session takes the read lock. Keep it that way: if a change makes a
   per-request write, it belongs behind a decision, not inside `session()`.

State is written **outside** the auth lock: a mutation releases its write guard,
then `handler::auth::persist` takes a read lock to reach `AuthState::persist`.
That method serialises writers with its own `persist` mutex and records the
last-written revisions behind a `written` mutex, so two writers cannot interleave
their files. Before this, up to three file writes happened with the lock held, so
a sign-in blocked every reader for the duration of the I/O.

`verify_csrf` reads under the same read lock. Password verification (`login_check`)
runs **outside** the lock entirely — Argon2 takes tens of milliseconds, and holding
the lock across it would stall every request in the process.

CSRF tokens are **not** persisted: sessions outlive a restart, tokens do not.
`session()` therefore mints a token on demand the first time a session asks, which
is what makes a restart recoverable — the client's next authenticated request gets
a working token. If you ever add CSRF persistence, keep that mint-on-demand path
or a restart will leave every live session unable to mutate.

## State writes are scoped per component

`AuthState::persist` writes a state file only when its revision counter advanced.
`Accounts`, `Sessions` and `AuditLog` each carry a `revision` bumped by every
mutation, and the snapshot in `AuthState`'s `written` mutex records what last
reached disk.

This matters because the files differ by orders of magnitude: `accounts.json`
holds every Argon2 hash, `audit.json` holds up to 500 entries, `sessions.json`
one row per live session. Before this, a sign-in rewrote all three. Now it
touches sessions and audit only. If you add a state component, give it a revision
counter and add it to `AuthState::persist` — do not fall back to "write everything".

The first persist in a process has no baseline and writes all components once.

## Observation is one round trip per tick

Every tick has to learn what systemd thinks of every workload. The naive shape is
three spawns each (`is-active` for the service, `is-active` for the bridge, `show`
for the restart count) — 150 processes every five seconds at fifty workloads, most
of the node's cost and none of its useful work.

`Activation::inspect_many` observes the whole set in one `systemctl show` with
`--property=Id --property=ActiveState --property=NRestarts`, matched by `Id=` in the
blank-line-separated transcript rather than by position. The trait provides the
per-unit loop as a default, so a fake records exactly what it did before, and the
`Systemd` impl falls back to that loop if the batched call fails — a transient
systemctl error must not blind the node for a tick.

If you add a backend, implement `inspect_many` rather than relying on the default;
the default is correct but it is the cost this replaced.

## The workload state lives in memory

`StateStore` keeps the last `State` it read or wrote and answers `read`/`load`
from that copy; `update` is a write-through under the same lock. The daemon is the
only writer — `lock_state` was an in-process mutex, never a file lock — so the copy
is authoritative between calls, and a dashboard poll no longer re-parses the file.

Consequence: editing `state.json` by hand while the daemon runs is invisible until
it restarts. That was already unsupported (one writer by design); it is now silent
rather than merely discouraged. If a second process ever writes state, this cache
must go or grow a change check.

## Measured on the node (2026-12)

Three workloads, Debian 13, 2 vCPU:

| Operation | Before | After |
|---|---|---|
| Observe every workload | 9 spawns, 151-162 ms | 1 spawn, 54-63 ms |
| Reconcile tick (no systemd) | — | 31-56 ms total before removing Git: source 29-52, spec 0-1, plan 0, apply 0-2 |

The old tick was dominated by the Git source step; local spec reads make everything else noise. The
observation win grows with workload count — it was three processes per workload,
now one for the whole set.

`GET /api/trace` exposes the same phase timings for the daemon's own ticks and for
each deployment start/stop, so the next measurement does not need a rebuild.

## What does not scale, and what to do

| Ceiling | Symptom | Next step |
|---|---|---|
| Whole-state rewrite per `update` | Write latency grows with workload count | Incremental storage (WAL or a row store); the cache already removed the read half |
| One `RwLock` over all auth state | Reader contention once authenticated traffic is heavy | Split by concern: accounts (rarely written) behind their own `RwLock`, sessions behind another, audit behind an append-only sink |
| `audit.json` rewritten per entry | every login rewrites up to 500 entries (~60 KB) | constant, not growing — `MAX_ENTRIES` bounds it — but wasteful. Append-only JSONL removes the rewrite; rotation then replaces the cap |
| Login limiter is in-process | A second instance has its own counters | Shared store (Redis) or move rate limiting to the edge |
| Sessions in one JSON file | Load/save is O(live sessions) | External session store keyed by id, with the same `(id, now) -> Option<Account>` interface `AuthState::account_for` already exposes |
| One daemon per node | No failover | The state files are the contract; they must move to shared storage first |

## Invariants that must survive any of that work

- Password verification never runs while a lock is held.
- A session is only created after the account is re-read and `can_view()` holds
  under the finishing lock — an account disabled mid-verify must not get a session.
- A CSRF token is bound to its session and is not reusable across session ids.
- Revoking a session is all-or-nothing: a failed or poisoned store is an error,
  never a silent no-op that reports success.
- Session ids, CSRF tokens, password hashes and env-file bodies never appear in
  `Debug` output.
