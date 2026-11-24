# Runtime Data Plane Design — Scale-to-Zero Podman/Quadlet Layer

Scope: per-app socket units, cold-start bridging, idle sweeper, network topology, health gating, resource limits, stack notes, timeline. Control plane (platformd internals, API) is specified by other agents; this doc only names the interfaces platformd consumes.

---

## 1. Socket activation deep-dive

### 1.1 Units per app (rendered by platformd from `apps.yaml`)

`~demo/.config/containers/systemd/<app>.socket`:

```ini
# app-portfolio.socket — rendered by platformd. Do not edit.
[Unit]
Description=Socket activation for app "%i"

[Socket]
ListenStream=127.0.0.1:8103
Accept=no
# Keep the listening socket alive even if nothing has ever activated the service
Service=%p.service
# Do not remove the socket file on service stop; user manager keeps listening
RemoveOnStop=no

[Install]
WantedBy=sockets.target
```

`~demo/.config/containers/systemd/<app>.service` (quadlet source `demo.portfolio.container`):

