# Admin operations

Everything here runs over loopback on the node. `platformd` binds
`127.0.0.1:8200`; there is no remote access and no authentication, matching
§2's "loopback-only, one admin" scope.

## The four verbs

| Action | Command |
| ------ | ------- |
| Declare or change a workload | edit `apps.yaml`, commit, push |
| Force a reconcile now | `POST /api/reconcile` |
| Inspect one workload | `GET /api/apps/NAME` |
| Unblock a workload | fix the cause, then `POST /api/apps/NAME/retry` |

Everything else is read-only. There is no way to start, stop or delete a
workload through the API: the git repo is the only source of truth, which is
the point of §1.

## Watch

```console
$ curl -s 127.0.0.1:8200/api/apps
{"generation":17,"apps":[{"name":"go-hello","lifecycle":"running","port":8101,"since":1795544248}]}
```

Or open `http://127.0.0.1:8200/` in a browser: the React console serves the
dashboard directly, and the JSON API polls every 5 seconds. Each row that
needs work carries a **Next step** hint.

## Diagnose

```console
$ curl -s 127.0.0.1:8200/api/apps/go-hello
{
  "generation": 13,
  "name": "go-hello",
  "lifecycle": "unconfigured",
  "port": 8101,
  "missing_env_file": "/home/apps/.config/apps/go-hello.env (mode 644, want 600)",
  "since": 1795544219,
  "next_step": "create the env file with mode 0600, then POST /api/apps/{name}/retry"
}
```

The `missing_env_file` field carries the real reason, not just the filename:
missing, wrong name, or wrong mode. For a workload that is `running`,
`waking` or `failed`, the response also carries the last 50 journald lines for
`app-NAME.service`, so a crash can be diagnosed without opening a shell:

```console
$ curl -s 127.0.0.1:8200/api/apps/go-hello | jq -r '.recent_logs[].message'
```

## Unblock

The documented recovery for an `unconfigured` workload (§6.3):

```console
$ chmod 600 ~/.config/apps/go-hello.env
$ curl -sX POST 127.0.0.1:8200/api/apps/go-hello/retry
{"name":"go-hello","retried":true}
```

A retry runs a full reconcile, so it also picks up any other change that is
pending. The same thing happens on the next scheduled tick; the endpoint just
does not make you wait for it.

## Change and redeploy

```console
$ $EDITOR apps.yaml          # bump idle_timeout, change an image digest, add a workload
$ git commit -am "bump idle timeout" && git push
$ curl -sX POST 127.0.0.1:8200/api/reconcile
{"generation":18,"commit":"445dfbd...","apps_seen":1,"configured":1,"routes":1,"transitioned":[],"unconfigured":[]}
```

The commit SHA in the response is what actually got applied. An empty
`transitioned` list with a non-empty commit means the spec changed but no
workload changed lifecycle — units are still re-rendered and reinstalled on
drift, which is covered by `reinstalled` in the daemon log.

A structural rejection (bad name, unpinned image, over budget) fails the
request with the rule that was violated and touches nothing:

```console
$ curl -sX POST 127.0.0.1:8200/api/reconcile
{"error":"memory budget 1632 MiB exceeds 1536 MiB (V7)"}
```

## Retire

Remove the entry from `apps.yaml`, commit, push, reconcile. The workload's
units are uninstalled, its route disappears, and its row leaves the dashboard.
Its port stays reserved in `ports.tbl` forever; reclaiming it is a manual,
auditable edit to that file (§6.2).

## What the admin cannot do

- Reach the API from anywhere but the node itself (O-2 measured that containers
  cannot either).
- Start or stop a specific workload. Traffic does that, and idle time stops it.
- Override a port. A name owns one port for life.
- Grant a workload more memory than the budget allows, even temporarily.

## Health checks

| Question | Command |
| -------- | ------- |
| Is the daemon up? | `systemctl --user is-active platformd` |
| Is the helper up? | `systemctl is-active platform-nginx` |
| Is the last applied state sane? | `cat /var/www/snapshot/status.json` |
| Is nginx serving the live table? | `curl -s 127.0.0.1:8081/_platform/gen` |
| Did the last ticks succeed? | `journalctl --user -u platformd -n 20` |

### Renaming the privileged helper (2026-12)

The root helper is now `platform-nginx` (was `platform-helper`) and its socket is
`/run/platform/nginx.sock` (was `/run/platform/helper.sock`). The two binaries agree on that
path through one constant, so they must be deployed together — an old helper and a new daemon
simply never meet.

There is no unit file in this repository; the host owns it. The change on the host is:

```
systemctl stop platform-helper
install -m 0755 target/release/platform-nginx /usr/local/libexec/platform-nginx
# edit the unit: ExecStart=.../platform-nginx ...   (flags are unchanged)
systemctl daemon-reload
systemctl start platform-nginx
systemctl status platform-nginx
```

The unit must also own the socket directory, because the helper binds into it and does not
create it (`RuntimeDirectory=platform` gives `/run/platform`, root-owned `0755`; a
`tmpfiles.d` line `d /run/platform 0755 root root -` does the same). Without it the helper
exits with `cannot bind /run/platform/nginx.sock`.

Then confirm the socket itself is `root:apps 0660` and in the group `PLATFORM_APPS_GID` — the
helper chowns it at bind time, which is what makes a restart need no manual step (O-4).

## Accounts and roles

The control plane has three roles. Nothing is hardcoded: the first owner is
created through `/auth/setup` at first boot, and every other account is made by
an owner.

| Role | Can view | Can operate (`/api/reconcile`, retry) | Can administer users |
| ---- | -------- | ------------------------------------- | -------------------- |
| viewer | yes | no | no |
| operator | yes | yes | no |
| owner | yes | yes | yes |

### First boot

With no accounts file, every page redirects to `/auth/setup`, which creates the
first **owner**. `/auth/setup` refuses to run once any account exists, so a
second owner cannot be claimed by an unauthenticated visitor.

### Configuration

```toml
[api]
secure_cookies = false      # set true behind TLS, adds Secure to the cookie
allow_registration = false  # true lets anyone self-register as a viewer
session_ttl_secs = 604800   # optional; defaults to 7 days
```

Paths are home-relative by default and can be overridden:

```toml
[paths]
accounts = ".local/state/platformd/accounts.json"
sessions = ".local/state/platformd/sessions.json"
```

Both files are written with mode `0600`. Passwords are stored as argon2id
hashes, never plaintext.

### Managing users

Open `/admin/users` as an owner:

- **Create** — new accounts start as `viewer`.
- **Role** — set viewer, operator or owner.
- **Disable / Enable** — a disabled account cannot sign in, and its sessions are
  refused on the next request.
- **Reset password** — also signs that user out of every session.
- **Delete** — removes the account and its sessions.

Two guards are enforced in the store, not the UI: the **last owner cannot be
deleted or demoted**, and an owner cannot disable or delete themselves.

### Sessions

Session IDs are 32 random bytes, held in an `HttpOnly` `SameSite=Lax` cookie and
stored server-side, so logout is immediate rather than waiting for expiry.
Sessions survive a daemon restart and are pruned on boot.

Login compares against a dummy hash when the username is unknown, so response
time does not reveal whether an account exists.

## The console

The console is a React single-page app served from `/`; its Tailwind-built
assets are embedded in the `platformd` binary. The old page routes serve the
same shell, and `/v2` is gone. JavaScript is required, so a `<noscript>` notice
links to sign-in.

| Page | Who | What it does |
| ---- | --- | ------------ |
| `/` | viewer+ | Dashboard, next-step hints, retry controls for operators |
| `/apps` | viewer+ | Every deployment on the node; open an app to see its state, logs, or edit its secrets |
| `/deployments/new` | operator | Name a deployment, tick services or add blank containers, fill secrets, review, deploy in one commit |
| `/admin/users` | owner | Create, promote, disable, delete users; reset passwords |
| `/admin/registries` | owner | Store per-registry pull credentials (owner-only `auth.json`); verify-before-save probes the registry, uncheck for LAN hosts |
| `/admin/audit` | owner | Who did what, newest first |
| `/auth/login`, `/auth/setup`, `/auth/register` | anonymous | Sign in, claim the first owner, self-register when enabled |

### CSRF

State-changing calls carry a token bound to the caller's session, either as a
`csrf` form field or an `X-CSRF-Token` header. A wrong token is refused with
`403` and nothing happens; a missing token follows the same rule the HTML forms
already had, so a POST with no token is not rejected while a bad one is.
Logout is checked too, so a third-party page cannot sign you out with a token
it does not have.

### Login throttling

Eight failed attempts for one username within five minutes lock that username
for five minutes. While locked, even the correct password is refused, and the
form says how long to wait. Successful sign-in clears the counter.

### Audit trail

Sign-ins, failed sign-ins, sign-outs, user creation, role changes, disables,
deletions, password resets and self-service password changes are all recorded
with actor, action, subject, and time. The newest 500 entries are kept in
`[paths] audit`, default `.local/state/platformd/audit.json`.

### Password changes

Your own change requires the current password, then signs out every session for
that account — including the one that made the change — so you sign in again
with the new one. An owner resetting someone else's password does the same to
that user.

### Reaching it

The console binds `127.0.0.1:8200`. The shipped nginx block
(`/etc/nginx/conf.d/platform-admin.conf`) proxies `127.0.0.1:8080` to it with
`X-Frame-Options: DENY`, `X-Content-Type-Options: nosniff` and
`Referrer-Policy: same-origin`.

Two ways in:

1. **SSH tunnel** — `ssh -L 8200:127.0.0.1:8200 helmyl@HOST`, then
   `http://127.0.0.1:8200`. No TLS needed because the tunnel is the transport.
2. **Public hostname** — point a DNS record at the node, add a TLS server block
   using that block as the template, and set `[api] secure_cookies = true` so
   the session cookie is only sent over HTTPS.

Do not expose port 8080 directly: it is plain HTTP.

## Backups

A workload opts in with a `backup` block in `apps.yaml`:

```yaml
  - name: go-hello
    volumes:
      - name: data
        path: /var/lib/app
    backup: { hour: 3, keep: 7 }
```

The reconciler exports every named volume with `podman volume export` and
gzips the stream to `[paths] backups/NAME/YYYYY-HHMMSS.tar.gz`. It runs once per
day in the configured hour; `keep` is how many archives survive, oldest pruned
first. The last successful run time lives in the state file.

`/backups` in the console lists every workload with a backup block, the last
run, and the archive count. Operators get a **Back up now** button, which runs
the same code path immediately.

Two deliberate limits: only *named* volumes are backed up (bind mounts are the
operator's own storage), and there is no restore command yet — an archive is a
plain gzipped tar of the volume, so restoring is
`podman volume import NAME < archive.tar.gz` with the gzip removed.

### Verified

```console
$ curl -sX POST .../workloads/go-hello/backup
Backed up go-hello to .../backups/go-hello/20782-031004.tar.gz (0 pruned)

$ tar xzf .../20782-031004.tar.gz -C /tmp/verify && cat /tmp/verify/file.txt
important-data

$ # two more runs with keep: 2
(1 pruned)
(1 pruned)
$ ls ~/.local/state/platformd/backups/go-hello/ | wc -l
2
```

## Last-good units and Restore

Every install writes three copies of a workload's units into
`[paths] lastgood/NAME/`: the socket, the bridge and the quadlet container. This
is the rollback cache, and it now has both a reader and a lifetime.

**Restore units** (dashboard, per row, operators only) copies them back over the
live unit files and runs `daemon-reload`. Use it when a unit is corrupted on
disk, or when a hand edit broke something:

```console
$ echo "# corrupted" > ~/.config/systemd/user/app-go-hello-bridge.service
$ # dashboard → Restore units
Restored 3 unit files for go-hello from last-good.
$ grep -c socket-proxyd ~/.config/systemd/user/app-go-hello-bridge.service
1
```

**Lifetime.** Retiring a workload deletes its last-good copies along with its
units, and each reconcile tick sweeps any `lastgood/NAME` directory whose
workload is no longer in `apps.yaml`:

```console
$ ls ~/.local/state/platformd/lastgood/
go-hello  worker-two      # worker-two was retired earlier
$ # after one tick
$ ls ~/.local/state/platformd/lastgood/
go-hello
```

Before this, a retired workload left three unit files behind forever, which is
how a node accumulates dead configuration. `uninstall` now reports six paths
instead of three: the units plus their cached copies.

## Integration tests

`crates/platformd/tests/integration.rs` drives real systemd user units, a real
rootless container and a real nginx. Nothing is mocked.

```console
$ PLATFORM_E2E=1 cargo test --release --test integration -- --test-threads=1
test a_connection_starts_the_bridge_and_an_idle_bridge_stops ... ok
test a_real_nginx_accepts_the_published_configuration ... ok
test the_container_unit_is_generated_by_quadlet ... ok
test the_helper_serves_and_publishes_through_a_real_socket ... ok
test units_land_on_disk_with_the_content_systemd_accepts ... ok
```

| Test | What only a real host can prove |
| ---- | ------------------------------ |
| `units_land_on_disk…` | systemd actually reads the rendered units (`list-unit-files` sees them) |
| `the_container_unit_is_generated_by_quadlet` | quadlet accepts `Volume=name:path` and `MemoryMax=64M`, and the limit reaches the cgroup as `67108864` |
| `a_connection_starts_the_bridge…` | the socket listens, a connection starts the bridge, `BindsTo` stops the container when the bridge goes |
| `a_real_nginx_accepts_the_published_configuration` | `nginx -t` accepts what the helper published |
| `the_helper_serves_and_publishes…` | the HPL/1 socket, candidate staging and promotion work end to end |

### Why they are opt-in and Linux-only

They need a systemd user session, rootless podman and the nginx binary, so they
cannot run on macOS or in a plain container. Without `PLATFORM_E2E=1` they return
"skipping", so a normal `cargo test` stays green anywhere.

### Isolation

Each test uses units named `app-e2e-*`, ports from 8180 up, and its own
throwaway directory for platformd state. `systemd --user` fixes its unit search
path at session start, so a temporary `HOME` is invisible to it — the units are
therefore installed into the real unit directories under `app-e2e-*` names, and
`Drop` stops them, uninstalls, reloads and deletes the throwaway state. Verified
after a run: `app-e2e-*` unit files = 0, and the real workloads are untouched.

Run them with `--test-threads=1`: they mutate the user systemd manager, which is
process-global.

## CI

`.github/workflows/ci.yml` has two jobs.

**`unit`** — matrix over Ubuntu and macOS. Runs `cargo fmt --check`,
`cargo clippy --all-targets -- -D warnings` and `cargo test --all-targets` in
`platformd/`. On Ubuntu it additionally asserts that the integration suite
*skips* rather than fails when `PLATFORM_E2E` is unset, so a laptop run stays
honest.

**`integration`** — Ubuntu only, after `unit`. Installs `podman` and `nginx`,
starts a systemd user manager (`user@<uid>.service`, which GitHub runners do not
provide), builds the test image from its own context directory, resolves the
image digest (the platform rejects unpinned images under V2), then runs:

```console
PLATFORM_E2E=1 cargo test --release --test integration -- --test-threads=1
```

Verified by simulating the job on the node before committing the workflow:
`cargo build --release --workspace` → `podman build` → digest resolution →
`5 passed; 0 failed`.

### Caveats worth knowing

- The runner installs no TLS certificate and no `cloudflared`, so the workflow
  proves the platform, not the tunnel.
- The integration job mutates the runner's own user systemd manager; that is
  fine on a disposable runner and would not be fine on a shared host.
- Package versions move (`ubuntu-latest` ships a newer podman over time). If a
  future podman changes quadlet's accepted syntax, this job fails before a
  deploy does — which is the point.
