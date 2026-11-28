# Open items: measured on the target node

Node: `ngingung`, Debian 13 (trixie), kernel 6.12.117, systemd 257.13, podman
5.4.2 with `pasta`, nginx 1.26.3, rootless, linger enabled. Measured 2026-11-24.

The design v3.5 gated implementation on five open items in §14. Four needed
hardware; all four are now closed by measurement, and two of them changed a
constant or a unit directive in the implementation.

## O-2 — is host loopback reachable from a container?

**No.** With the API live and answering `200` on the host:

```text
podman run --rm IMG wget -T2 http://127.0.0.1:8200/api/apps
  -> Connection refused
podman run --rm IMG wget -T2 http://host.containers.internal:8200/api/apps
  -> Connection refused
```

`pasta` gives each container its own loopback, and `host.containers.internal`
maps to the gateway address, which does not reach host `127.0.0.1`.

**Consequence:** the hedge in §3 ("if O-2 finds host loopback reachable from
containers, call the API") is unnecessary. A container escape cannot reach the
API over loopback. The rest of the §3 threat model stands unchanged: an escape
yielding host code runs as the `apps` uid and can read state and env files
directly. O-10 tracks that.

## O-3 — does quadlet honour `StartLimit*`?

**Yes, verbatim.**

```text
systemctl --user show app-go-hello.service -p StartLimitIntervalUSec --value
  5min
systemctl --user show app-go-hello.service -p StartLimitBurst --value
  3
```

**Consequence:** three exits in five minutes stops the restart loop, which is
what the `failed` state assumes. No change to the design.

## O-4 — does `systemd-socket-proxyd` refuse-and-close, or hold the client?

**Refuse-and-close**, on systemd 257 as §4.4 predicted. With the socket unit
listening and no container running:

```text
curl -m 20 http://127.0.0.1:8101/healthz
  -> http=000  time=0.078  wall=114 ms
```

Nothing is held. Once the container is up, the same request returns `200` in
3 ms.

**Consequence:** fail-fast holds, and nginx's timeouts never come into play on
the cold path.

## O-9 — what is the real per-workload overhead?

Measured idle with one busybox workload:

| Component | Resident |
| --------- | -------- |
| `conmon`  | 2.1 MiB  |
| `pasta`   | 23.1 MiB |
| container | 42.9 MiB peak |

§6.1 budgets a flat 8 MiB per workload for "conmon, the bridge and rootless
network overhead". `conmon` plus the bridge fit. `pasta` alone is 23 MiB.

**Decision: the constant is now 32 MiB**, rounding 2.1 + 23.1 + the bridge up
to a power of two. The consequence is arithmetic the design text did not have:
`1536 MiB / (64 MiB floor + 32 MiB overhead) = 16` workloads, not 21. The
`MAX_APPS` cap of 24 still holds, but at the 64 MiB profile floor the budget
binds first at 16. A node that switches to a cheaper network backend can lower
the constant again, and the arithmetic follows from the constant.

## O-10 — should `platformd` have its own uid?

Still open, and now a smaller concern than §3 assumed: O-2 showed the API is not
reachable from inside a container, so the cheap attack path is closed. The
remaining exposure is a full host-code escape, which already reads state files
as the `apps` uid. Left open deliberately for a later revision.

# Findings that changed the implementation

Running the design against real systemd and nginx surfaced three defects that
no amount of code reading would have caught. All three are fixed, each with a
regression test.

## 1. `SuccessExitStatus` belongs in `[Service]` for quadlet units

Placed in `[Unit]`, systemd silently ignores it for quadlet-generated services,
so podman's exit code 137 on a clean stop marked the container `failed` instead
of `inactive`, and `Result` read `exit-code`. Moving the directive to
`[Service]` gives the behaviour §4.3 describes: `inactive`, `Result=success`.

## 2. `Restart=on-failure` cannot tell a stop from a crash

Once 137 counts as success (fix 1), a `kill -9` also looks successful and the
container never comes back — which breaks the restart policy in §5. `Restart=`
`always` is the correct directive: an explicit stop job from `BindsTo=` is not
restarted, while any unexpected exit is. Verified both directions:

```text
podman kill -9 container   -> unit active, NRestarts=1
systemctl stop bridge      -> unit inactive, Result=success
```

## 3. Units were only re-rendered on lifecycle transitions

A commit that changed only `idle_timeout` produced `routes Applied` and a new
generation, but left the bridge unit at the old `--exit-idle-time`. The
reconciler now compares rendered units against the files on disk every tick and
reinstalls on drift, so config-only commits deploy. Regression test:
`a_config_only_commit_rerenders_the_units`.

# Verified behaviour on the node

| Behaviour | Result |
| --------- | ------ |
| Reconcile from a git repo | commit SHA appears in the report |
| Cold request | `000` in 60 ms, nothing held |
| Cold path through nginx | `503` + `Retry-After: 2` + waking page body |
| Warm request | `200` in 3 ms |
| Public path | `200`, body `hello-from-app` |
| Scale to zero | socket `active`, bridge `inactive`, container `inactive`, `Result=success` |
| Crash recovery | container `kill -9` → restarted, `NRestarts=1` |
| Config-only commit | bridge unit re-rendered, `--exit-idle-time` updated |
| nginx publish | candidate validated by `nginx -t`, promoted, reloaded |
| API + snapshot + dashboard | `200`, snapshot written to `/var/www/snapshot/status.json` |
| `/_platform/gen` | serves the live route table |

# Findings from running the full admin flow

Exercising declare → diagnose → unblock → retire on the node surfaced five
defects that only appear end to end. All are fixed, each with a regression
test where the failure is testable off-target.

## 1. `MemoryMax=64MiB` was silently ignored

systemd does not accept `MiB` as a unit suffix. Every workload ran with
`MemoryMax=infinity`, so the V6/V7 budget was enforced on paper only.

```text
systemd[1034]: Invalid memory limit '64MiB', ignoring: Invalid argument
$ systemctl --user show app-go-hello.service -p MemoryMax --value
infinity
```

Found in the new `recent_logs` field of `GET /api/apps/NAME`, which is the
reason that endpoint exists. Fixed by rendering `MemoryMax=64M`; verified live:

```text
$ systemctl --user show app-go-hello.service -p MemoryMax --value
67108864
```

Regression test: `container_unit_carries_resources_and_restart_policy` asserts
that no `MiB` reaches a systemd directive.

## 2. The container port was never communicated to the image

The platform publishes `port + 1000` (`8101` becomes `9101`) and assumes the
image listens there. A second workload at `8102` needed to listen on `9102`,
and no image can guess that. Units now carry `Environment=PORT=<container
port>`, so an image binds what the platform publishes.

## 3. A config-only change did not restart a running bridge

Units were re-rendered on drift, but a bridge already running kept the old
`--exit-idle-time` in its command line, so an `idle_timeout` change did not take
effect until something stopped it.

```text
$ ps -o args= -p $(systemctl --user show app-worker-two-bridge -p MainPID --value)
... --exit-idle-time=600 ...        # unit file said 60
```

Fixed by restarting a bridge only when it is currently active, which avoids
disturbing a workload that is serving traffic.

## 4. The helper socket needed a manual `chgrp` after every restart

`/run/platform/helper.sock` was created `root:root 0755`, so `platformd` (uid
`apps`) got `Permission denied` on the first tick after any helper restart.
Fixed: the helper sets mode `0660` and chowns the socket to `PLATFORM_APPS_GID`
at bind time. Verified that a restart now needs no manual step.

## 5. `--exit-idle-time` does not arm until a connection is accepted

Measured in §4.3 of the design. A bridge that has never proxied anything runs
forever. Harmless for memory (the container is stopped either way) but it means
"the bridge always exits when idle" is only true after first traffic. Documented
rather than worked around.

# Admin flow verified end to end

| Step | Result |
| ---- | ------ |
| Declare a workload in git, reconcile | `gen 18`, appears as `unconfigured` |
| Diagnose it | `missing_env_file` names the path and the reason |
| Unblock | `POST /api/apps/worker-two/retry` → `retried: true` |
| Serve traffic | `200`, body from the app, via nginx |
| Change `idle_timeout` in git | unit re-rendered, running bridge restarted |
| Scale to zero | bridge `inactive` at exactly the configured 90s |
| Structural rejection | `{"error":"memory budget 1632 MiB exceeds 1536 MiB (V7)"}`, nothing touched |
| Retire | units uninstalled, route removed, row gone, port still reserved |

# Unbounded memory growth in the control plane

Found by reading the request path rather than by a crash. Three maps in
`AuthState` grew without bound; only one was ever pruned, and only once at boot.

## The leak

`session()` runs on **every authenticated request** and called
`csrf.issue(...)`, which minted a fresh 48-character token each time and stored
it in a `BTreeMap`. The dashboard refreshes every 5 seconds, so a single open
tab produced ~17k live tokens per hour, each retained for 24 hours. At roughly
100 bytes per token that is ~40 MB per tab before anything is reclaimed, on a
daemon that is supposed to stay up for months.

Two more maps were unbounded in the same way:

| Map | Growth vector | Pruned before? |
| --- | ------------- | -------------- |
| CSRF tokens | one per authenticated request | never |
| Login limiter | one entry per distinct username tried | only inside `check()` for that username |
| Sessions | one per sign-in | boot only |

The limiter is the nastiest: an attacker spraying random usernames creates one
entry each, and `expire()` only touches the key being checked.

## The fix

- `CsrfTokens` keeps **one token per session**, keyed by a fingerprint of the
  session id, and reuses it until the TTL lapses. `issue()` is now O(1) and
  idempotent, so the 1000-request test leaves one token.
- `AuthState::housekeeping()` prunes sessions, CSRF tokens and limiter records
  in one pass. The daemon calls it on every reconcile tick and persists only
  when something actually changed.
- Logout now drops both the session and its CSRF token instead of leaving the
  token to expire.

## Verified

```console
$ # 1000 authenticated requests against a fresh daemon
rss before  21 MiB
rss after    2 MiB   # allocator returned the per-request churn
$ # 500 more
rss          2 MiB   # flat
```

Unit test `many_requests_do_not_grow_the_store` renders 10,000 tokens for one
session and asserts the store holds exactly one.

The lesson worth recording: a zero-allocation goal in the design does not
survive a `HashMap` that is written once per request and never swept.

# Regression tests for the defects found on the node

Every bug in this document was found by running the platform against real
systemd, podman and nginx — none by a unit test. Tests alone had never touched
the broken code, because every reconcile test sets `manage_systemd = false`,
which is the flag that disables the calls that were failing.

So each defect now has a test that pins the exact failure. They are pure — no
systemd, podman, nginx or network — because the bug in every case was in what we
*generate* or how we *interpret output*, which is checkable without the host.

`crates/platform-control/tests/regressions.rs` and
`crates/platform-helper/tests/nginx.rs` hold them.

## Proven to bite

A regression test that cannot fail is decoration. Each guard was verified by
reverting the fix and watching the test fail:

| Reverted | Test that failed |
| -------- | --------------- |
| `MemoryMax=64M` → `64MiB` | `memory_limit_uses_a_systemd_unit_not_mib` |
| `Volume=name` → `name.volume` | `a_named_volume_is_referenced_by_bare_name` |
| `SuccessExitStatus` removed, `Restart=on-failure` | `a_clean_stop_can_be_told_apart_from_a_crash` |
| CSRF reuse disabled | `one_token_per_session_does_not_grow` (and two others) |
| `routes_applied` forced true | `an_unpublished_tick_is_reported_as_a_failure` |

Without this pass, the `routes_applied` guard would have been dead weight: the
HTTP-level test passed even with the reporting forced to success, because it only
asserted "a notice or an error appeared". The check moved into
`TickSummary::outcome_message()`, where it is actually testable.

## What is still not covered by tests

The seams remain: `systemctl`, `podman volume export`, `git`, `journalctl` and
`nginx -t`/reload are invoked directly, so their real behavior is only verified
by running the thing. The regression set locks down the *contract* each of those
calls depends on (the directive we emit, the status string we parse, the archive
we produce), which is the part that regresses silently.

`service_status::parse_status` was extracted for exactly this reason: the
interpretation of `is-active` output is now tested, while the call itself is as
thin as it can be.
