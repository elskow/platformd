# Installation & Dependencies

`platformd` runs as two version-locked binaries:
- **`platformd`** — unprivileged daemon + web console (runs inside a user systemd session for `platformd` with rootless Podman).
- **`platform-nginx`** — small root helper that renders Nginx vhost configs atomically over `/run/platform/nginx.sock` (authorized via `SO_PEERCRED`).

## Supported Linux Distributions

- Ubuntu 22.04 LTS / 24.04 LTS (`x86_64`, `aarch64`)
- Debian 12+ (`x86_64`, `aarch64`)
- Fedora 39+ (`x86_64`, `aarch64`)
- NixOS (see [nixos.md](nixos.md))

## Required & Optional Host Dependencies

| Tool | Required | Purpose |
| --- | --- | --- |
| `systemd` (user session + linger) | Yes | Supervises `platformd` and container Quadlet units |
| `podman` (rootless) | Yes | Runs workloads without root privileges |
| `nginx` | Yes | Edge reverse proxy for apps and the web console |
| `uidmap` / `shadow-utils` | Yes | Provides `newuidmap`/`newgidmap` for rootless Podman |
| `dbus-user-session` (Debian/Ubuntu) | Yes | Allows `systemctl --user` to connect |
 | `certbot` | Public TLS mode | Automated HTTP-01 Let's Encrypt certificates |
 | `openssl` | Yes | Validates TLS certificates/keys (`-checkend`, hostname, key match) |
 | `sudo` or `runuser` | Yes | Runs the user `platformd` systemd commands during install/upgrade |
 | `nix` (flakes enabled) | Optional | Required only for Git-driven Nix flake builds |
 | `gzip` | Optional | Compresses scheduled volume backups |

## Interactive Installer

Run:

```bash
curl -fsSL https://raw.githubusercontent.com/elskow/platformd/main/scripts/install.sh | sudo bash
```

You will be prompted to choose:
- **Auto-install** — installs missing packages, creates the `platformd` user, downloads SHA-256 verified binaries, configures Nginx, and starts services.
- **Review step-by-step** — prompts before each individual package and configuration change so you can inspect or skip steps.

### Common Flags

| Flag | Description |
| --- | --- |
| `--yes` | Non-interactive install using defaults or passed flags |
| `--review` | Always prompt before every step |
| `--mode public\|tunnel` | Choose direct `:80/:443` TLS or local `127.0.0.1:80` tunnel mode |
 | `--tls certbot\|wildcard` | TLS strategy for `public` mode (`wildcard` requires both `--tls-cert` and `--tls-key`) |
| `--domain <suffix>` | Wildcard app suffix (e.g. `apps.example.com`) |
| `--console-host <host>` | Console hostname (e.g. `console.example.com`) |
| `--email <addr>` | Let's Encrypt email for certificate expiry notices |
| `--with-nix` / `--no-nix` | Force or skip Nix installation |
| `--version <tag>` | Install a pinned release tag (e.g. `v0.1.0`) |
| `--dry-run` | Preview actions without modifying the host |
| `--upgrade` | Upgrade binaries atomically without touching config/data |
| `--uninstall` | Stop/disable services and remove binaries/units |

The installer validates hostnames, wildcard email, and TLS paths before writing `config.toml` (escaping TOML values), creates `/var/www/snapshot` owned by `platformd` plus `/etc/letsencrypt`, `/var/lib/letsencrypt`, `/var/log/letsencrypt`, and `/run/platform`, wires `/etc/nginx/nginx.conf` with a backup, disables the stock `/etc/nginx/sites-enabled/default` site (backed up alongside), and runs `nginx -t` before enabling/reloading nginx. If `nginx -t` fails, the previous config and default site are restored and installation stops. In review mode, required steps (dependencies, user setup, release install, config write, nginx wiring, service start) abort on decline; only optional steps such as Nix installation can be skipped. With `--with-nix`, a `/etc/profile.d/platformd-nix.sh` PATH profile is added and the platformd user service includes the Nix profile/bin paths.

## First-Run Owner Setup

After installation finishes, open `https://<console-host>/auth/setup` (or `http://127.0.0.1:8200/auth/setup` behind a tunnel) right away to create the initial owner account. The setup route stays open until the first owner account is created.

## Checking Prerequisites

```bash
sudo -u platformd XDG_RUNTIME_DIR=/run/user/$(id -u platformd) platformd --check
```

## Upgrading & Uninstalling

```bash
# Check for updates
platformd upgrade --check

# Upgrade both binaries atomically and restart services
curl -fsSL https://raw.githubusercontent.com/elskow/platformd/main/scripts/install.sh | sudo bash -s -- --upgrade

# Uninstall (asks before deleting /var/lib/platformd)
curl -fsSL https://raw.githubusercontent.com/elskow/platformd/main/scripts/install.sh | sudo bash -s -- --uninstall
```
