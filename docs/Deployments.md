# Deployments

A deployment is the unit a user thinks in: "this app is a web, a database, a
cache". It is not a container runtime concept. Grouping costs **0 MiB**;
sleeping costs **0 MiB**. Both facts decided the design.

## What was measured on the node

| State | Resident | Measured |
|---|---|---|
| asleep | socket unit only, no process | ~0 MiB |
| awake web | bridge (`systemd-socket-proxyd`) | 7 MiB |
| | conmon per container | 2 MiB |
| | the container | 7–11 MiB |
| pod infra container | one per pod | 49 kB |
| `kube play --replace` | cold start of a pod | 634 ms |

platformd fixed cost: 2 MiB. platform-helper: <1 MiB. nginx: 9 MiB.

## The three runtimes considered

### `podman compose` — rejected

Needs an external provider (`docker-compose` v2) that is not installed:

```
$ podman compose version
Error: looking up compose provider failed
```

It never wraps systemd, so restart policy, journald logs, boot ordering and
socket activation are all lost. Literature consensus is that it is a
development tool, not a deployment tool.

### `podman kube play` / quadlet `.kube` — rejected for the default path

Verified working: pods, Deployments, shared netns between siblings, `--replace`
restarts in 634 ms, infra container at 49 kB.

Rejected because a pod is all-or-nothing. Socket activation inside a pod
requires the application to accept an inherited file descriptor
(`--preserve-fds=1`), which no database does. There is no way to sleep one
service of a pod and wake it on traffic. We would save ~2–4 MiB per stack and
lose scale-to-zero entirely.

### per-container quadlet + a systemd target — chosen

Measured:

```
systemctl start deployment-shop.target  → all members active
systemctl stop  deployment-shop.target  → all members inactive
stop one member (PartOf=)               → the whole deployment goes down
```

Zero memory cost, atomic start and stop, and every member keeps its own
socket so a web workload can still sleep.

## How it is expressed

```yaml
apps:
  - name: shop-web
    kind: web
    deployment: shop
    port: 8101
    links: [shop-db]
  - name: shop-db
    kind: service
    deployment: shop
    port: 5432
    health: tcp
```

Rules:

- Workloads that share `deployment:` become one card in the console.
- `links` may not cross a deployment boundary (`Violation::CrossDeploymentLink`).
  An ungrouped workload is its own namespace.
- A member renders `PartOf=deployment-<name>.target`.
- The target renders `Requires=` and `After=` for its **always-on** members
  only. A sleeping member stays out: starting it from the target starts its
  bridge without a socket fd and `systemd-socket-proxyd` exits with
  `Didn't get any sockets passed in`. Sleeping members come up when their
  socket fires.
- Start is **arm, then start the target**; Stop is **stop the target, then
  disarm**. A member carries `PartOf=`, so stopping one member while the
  target is up tears the whole deployment down. Arming a socket also stops
  its bridge first, because systemd refuses to listen while the triggered
  service is already active.
- Stopping a deployment stops its members' sockets and bridges. A request then
  gets `503` from nginx and never reaches a container; nothing wakes it. The
  stop is recorded in `state.json` and survives a reconcile.

## Lifecycle

| Lifecycle | Meaning |
|---|---|
| `unconfigured` | readiness failed (missing env file, wrong mode) |
| `stopped` | deliberately stopped by an operator; reconcile will not restart it |
| `asleep` | web workload idle; socket armed; next request wakes it |
| `waking` | container starting |
| `running` | serving |
| `failed` | restarting repeatedly or unit latched |

A **sleeping web workload is healthy**; a sleeping service is not. The
deployment card is `running` when every member is healthy under that rule,
`stopped` when nothing is running and every member is idle, `partial` otherwise.

## Budget

`budget_mib` in `config.toml` (default 1536) caps what the declared workloads
may commit. Each workload is charged its own `mem` plus a measured per-kind
overhead: `web 16`, `service 8`, `job 4` MiB. On a 4 GiB box that admits
roughly 19 floor web workloads instead of the 16 the old flat 32 MiB figure
allowed.
