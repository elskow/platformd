# Ingress & TLS (`public` vs `tunnel`)

`platformd` always uses **Nginx** as the edge proxy, managed atomically by `platform-nginx` (`nginx -t` validation + symlink swap + rollback on reload failure).

## Mode 1: `public` (Direct VPS on ports 80/443)

Recommended for standard Linux VPSes with public DNS pointed directly at the server (`A`/`AAAA` records for `*.<domain>` and `console.<domain>`).

```toml
[dns]
suffix = "apps.example.com"

[api]
secure_cookies = true
public_url = "https://console.example.com"

[ingress]
mode = "public"
tls_mode = "certbot" # "certbot" | "wildcard" | "external"
console_host = "console.example.com"
acme_email = "ops@example.com"
```

### TLS Strategies in `public` Mode

1. **`certbot` (default):** `platform-nginx` first publishes an HTTP-01 challenge location (`/.well-known/acme-challenge/`) plus the HTTP/ready config and returns `Applied` immediately. A background worker runs `certbot certonly --webroot --config-dir <certbot_config_dir>` sequentially for pending hosts (default config dir `/etc/letsencrypt`, so live files resolve as `/etc/letsencrypt/live/<host>/{fullchain,privkey}.pem`), then re-publishes the config so the host switches to `:443` HTTPS with a `301` redirect from `:80`. Failed attempts retry after a 60s backoff; a 6h check renews certbot certificates expiring within 30 days. Issuance failures are logged without failing `Apply`. Both the NixOS module and installer pass `--certbot-config-dir /etc/letsencrypt` and create/whitelist `/etc/letsencrypt`, `/var/lib/letsencrypt`, and `/var/log/letsencrypt` for certbot's work and log directories.
2. **`wildcard`:** Configure `tls_cert` and `tls_key` pointing at a wildcard certificate covering `*.<suffix>`. Every new app under your DNS suffix serves HTTPS immediately with zero per-app issuance delay. Both paths must be readable by the root helper; in NixOS the key is a runtime path string and is not copied into the Nix store.
3. **`external`:** Reads certificates managed by another tool under `--acme-dir` (default `/etc/letsencrypt/live`, NixOS `/var/lib/acme`), as `<host>/{fullchain,key}.pem`. On NixOS, `services.platformd.ingress.enableACME = true` selects this mode and expects pre-provisioned `/var/lib/acme/<host>/fullchain.pem` and `/var/lib/acme/<host>/key.pem` (for example from `security.acme.certs`). Certificates valid for less than 30 days remain usable with a warning because external mode has no renewal mechanism.

Certificates are validated with `openssl` (`--openssl-bin`, default `openssl`): the private key must not be group/world accessible, the certificate must be unexpired and cover the host, and the certificate and key must match. Public TLS publications also install a single default `:443` server with `ssl_reject_handshake on;` so requests without SNI cannot hit the first app vhost.

-> In `public` mode, `platform-nginx` does **not** trust `CF-Connecting-IP` headers from arbitrary internet clients; it uses `$remote_addr` directly and forwards `X-Forwarded-For: $remote_addr` in both HTTP-only and HTTPS vhosts.

## Mode 2: `tunnel` (Cloudflare Tunnel / External Proxy)

Default when `[ingress]` is omitted (preserves backwards compatibility). `platform-nginx` listens only on `127.0.0.1:80` and trusts loopback `CF-Connecting-IP` / `X-Forwarded-Proto` headers.

Example `/etc/cloudflared/config.yml`:

```yaml
tunnel: <your-tunnel-id>
credentials-file: /etc/cloudflared/<your-tunnel-id>.json

ingress:
  - hostname: console.example.com
    service: http://127.0.0.1:80
  - hostname: "*.apps.example.com"
    service: http://127.0.0.1:80
  - service: http_status:404
```

The installer and NixOS module create `/var/www/waking`, `/var/www/acme`, and `/var/www/snapshot` (owned by the platformd user for `status.json`); the NixOS module also manages certbot directories and service whitelists for `/etc/nginx`, `/var/www/waking`, `/var/www/acme`, `/run/platform`, `/etc/letsencrypt`, `/var/lib/letsencrypt`, `/var/log/letsencrypt`, and `/var/lib/acme`.

Both modes automatically configure:
 - WebSocket upgrade headers (`Upgrade` / `Connection`)
 - SSE-friendly streaming (`proxy_buffering off; proxy_read_timeout 1h;`)
 - Branded waking (`502`/`504` → `503`), `404`, and `500` pages
 - Loopback `127.0.0.1:8080/nginx_status` `stub_status` metrics
 - Publication rollback restores both the active config symlink and the waking/error page files if `nginx -t` or reload fails
