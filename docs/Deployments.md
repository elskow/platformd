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

platformd fixed cost: 2 MiB. platform-nginx: <1 MiB. nginx: 9 MiB.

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
(`--preserve-fds=1`), which no database does, and there is no per-service
stop/start without tearing down the pod. Dependency-aware service sleep is
impossible inside one pod. We would save ~2–4 MiB per stack and lose
scale-to-zero entirely.

### per-container quadlet + a systemd target — chosen

Measured:

```
systemctl start deployment-shop.target  → jobs start; services and web stay asleep
systemctl stop  deployment-shop.target  → jobs stop; services stay until the daemon stops them
stop a service                          → its deployment target stays up
```

Zero memory cost, one daemon transaction for deployment start/stop, and every
web member keeps its own socket so it can still sleep.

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
- A web member and a job render `PartOf=deployment-<name>.target`. A service
  does not: the sleep controller stops a service without stopping its
  deployment. Deployment stop still stops every member explicitly.
- The target renders `Requires=` and `After=` for jobs only. Services and web
  workloads stay out. A sleeping member comes up when a dependent's
  `Wants=` edge starts it, or when an operator starts the deployment.
- The daemon's Start is **arm, then start the target**; its Stop is
  **disarm, stop members in reverse link order, then stop the target**. A raw
  target stop does not stop services, because they have no `PartOf=`. Arming a
  socket also stops its bridge first, because systemd refuses to listen while
  the triggered service is already active.
- Stopping a deployment stops its members' sockets and bridges. A request then
  gets `503` from nginx and never reaches a container; nothing wakes it. The
  stop is recorded in `state.json` and survives a reconcile.

### Service sleep

Services have no listening socket of their own. A service sleeps only after
every workload that links to it has been idle for its `idle_timeout`; the timer
starts when the last direct dependent leaves `running`/`waking`. Transitive
dependents are considered, so a service chain drains from the edge inwards.

A service wakes through the existing `Wants=app-<name>.service` edge in its
dependent's unit. Starting a web container therefore starts its database
before the web unit, and a direct connection to a stopped service cannot wake
it. A service stop is recorded as `asleep`, not `stopped`.

## Lifecycle

| Lifecycle | Meaning |
|---|---|
| `unconfigured` | readiness failed (missing env file, wrong mode) |
| `stopped` | deliberately stopped by an operator; reconcile will not restart it |
| `asleep` | web has no traffic; service has no active dependents |
| `waking` | container starting |
| `running` | serving |
| `failed` | restarting repeatedly or unit latched |

A **sleeping web workload is healthy**; a sleeping service is not. A service
only sleeps when it has no active dependents, so a deployment cannot report
healthy while a running workload needs a stopped service. The deployment card
is `running` when every member is healthy under that rule, `asleep` when every
member is asleep, `stopped` when nothing is running and every member is idle
but at least one is stopped, and `partial` otherwise.

## Budget

`budget_mib` in `config.toml` (default 1536) caps what the declared workloads
may commit. Each workload is charged its own `mem` plus a measured per-kind
overhead: `web 16`, `service 8`, `job 4` MiB. On a 4 GiB box that admits
roughly 19 floor web workloads instead of the 16 the old flat 32 MiB figure
allowed.
