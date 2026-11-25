# Deployment behind Cloudflare Tunnel

The node has no public IP. Cloudflare Tunnel (`cloudflared`) provides one
outbound connection to Cloudflare's edge; Cloudflare terminates TLS and forwards
to nginx on the node. Everything the platform does — socket activation, the
waking page, cold-path 503 — is unchanged, because the tunnel is a dumb pipe to
nginx, not a router.

```text
visitor → Cloudflare edge (TLS) → cloudflared → 127.0.0.1:80 (nginx)
                                                     ↓ Host routing
                                        127.0.0.1:81NN → bridge → container 91NN
```

## Why the tunnel targets nginx, not the workloads

One ingress rule covers every hostname:

```yaml
ingress:
  - hostname: "*.stupid.helmyl.com"
    service: http://127.0.0.1:80
  - service: http_status:404
```

nginx still picks the backend by `Host`, so adding a workload is a reconcile and
an nginx reload — it never touches the tunnel. Rewriting `cloudflared` config per
deploy would restart the tunnel and drop every live connection.

## Hostnames

`[dns] suffix` in `platformd`'s config decides the hostname:

```toml
[dns]
suffix = "stupid.helmyl.com"
```

A workload named `go-hello` becomes `go-hello.stupid.helmyl.com`. The suffix is
validated as a hostname and threaded through the route table to the helper, so
there is exactly one place that decides it.

**One label deep.** Cloudflare's Universal SSL covers `*.helml.com` and
`*.stupid.helmyl.com` but not `*.alice.stupid.helmyl.com`, so names are flat:
`alice-blog`, not `blog.alice`.

An empty suffix yields bare names (`go-hello`), which is only useful for a local
`/etc/hosts` test.

## Headers the platform relies on

Cloudflare adds `CF-Connecting-IP` and `X-Forwarded-Proto`. nginx forwards both
to the workload:

```nginx
proxy_set_header X-Forwarded-Proto $http_x_forwarded_proto;
proxy_set_header X-Real-IP         $http_cf_connecting_ip;
proxy_set_header X-Forwarded-For   $http_cf_connecting_ip;
```

Consequences worth knowing:

- **Client IPs are only visible if you trust these headers.** Anything on the
  node can spoof them, so the console's login throttling keys on username, not
  IP.
- Set `[api] secure_cookies = true` once the console is reached over HTTPS, or
  the session cookie travels without `Secure`.

## The catch-all

`default.conf` is published alongside the routes:

```nginx
server { listen 80 default_server; server_name _; return 404; }
```

Without it an unknown `Host` fell through to Debian's `sites-enabled/default`
and served the nginx welcome page. **That stock site must be removed** — it
declares its own `default_server` on port 80 and makes every reload fail with
`a duplicate default server`.

## Verified on the node

```console
$ curl -H "Host: go-hello.stupid.helmyl.com" http://127.0.0.1/
503                                     # cold: container asleep

$ curl -H "Host: go-hello.stupid.helmyl.com" http://127.0.0.1/
hello-from-app                          # warm, 200 in ~3 ms

$ curl -H "Host: nope.example" http://127.0.0.1/
404                                     # catch-all, not the nginx welcome page
```

## Cloudflare cache and the waking page

The cold path returns `503` with `Retry-After: 2`. Cloudflare does not cache
503 by default, and the waking page is served with `Cache-Control: no-store`, so
a waking app is never served from cache. If you add a Cache Rule later, exclude
the hostnames the platform serves.
