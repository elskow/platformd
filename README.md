# platformd

**A scale-to-zero, self-hosted PaaS for a single server — powered by Nix, rootless Podman, and systemd.**

`platformd` is a lightweight single-server PaaS built with Rust, rootless Podman, systemd, and Nginx. Deploy via Git-driven Nix flakes (with local `nix run .#dev` parity), container images, or Docker Compose — `platformd` handles builds, live SSE build logs, automatic HTTPS routing, sleep-on-idle / wake-on-request, backups, and web-based configuration. Turn off scale-to-zero or fleet resource limits globally (or mark individual web apps `always_on`) whenever you want a traditional always-on container host.

## Highlights

- **Single server, zero cluster tax:** runs rootless Podman Quadlets supervised by user systemd.
- **Nix flake builds + local Podman import:** test locally with `nix run .#dev`, push to GitHub, and build straight into Podman with no external container registry required.
- **Dual edge ingress & TLS:** run directly on ports `:80`/`:443` with `certbot` / wildcard TLS (`public` mode), or behind Cloudflare Tunnel on `127.0.0.1:80` (`tunnel` mode).
- **Scale-to-zero or always-on:** idle web apps freeze quickly and stop cleanly behind systemd socket activation, waking on the next HTTP request — or turn off scale-to-zero and resource limits globally (or per app with `always_on`) for a traditional always-on PaaS.
- **Full white-labeling:** customize display name, logo, favicon, accent color, custom CSS, root `/` mode (`landing` | `login` | `custom`), and waking/404/500 error pages live under **Settings → Branding**.

## Quickstart (Linux VPS)

Supports Ubuntu 22.04/24.04, Debian 12+, and Fedora 39+ on `x86_64` and `aarch64`.

```bash
curl -fsSL https://raw.githubusercontent.com/elskow/platformd/main/scripts/install.sh | sudo bash
```

The installer offers two modes:
1. **Auto-install** — installs missing dependencies (`podman`, `nginx`, `uidmap`, optional `certbot` and `nix`), creates the `platformd` user with linger, verifies SHA-256 release binaries, and starts both systemd services.
2. **Review step-by-step** — prints and prompts before every package and system change.

For non-interactive installs, pass `--yes --mode=public --domain=apps.example.com --console-host=console.example.com --email=ops@example.com`.

## Quickstart (NixOS)

Add `platformd` as a flake input and enable `services.platformd`:

```nix
{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    platformd.url = "github:elskow/platformd";
  };

  outputs = { nixpkgs, platformd, ... }: {
    nixosConfigurations.myserver = nixpkgs.lib.nixosSystem {
      system = "x86_64-linux";
      modules = [
        platformd.nixosModules.default
        {
          services.platformd = {
            enable = true;
            domain = "apps.example.com";
            consoleHost = "console.example.com";
            ingress = {
              mode = "public";
              # certbot is the default; set enableACME = true + acmeEmail for external /var/lib/acme certs
            };
          };
        }
      ];
    };
  };
}
```

## Deploying your first Nix app

```bash
nix flake init -t github:elskow/platformd
nix run .#dev        # verify locally with exact server env
git push origin main # platformd builds & loads into rootless Podman
```

Or deploy containers / Docker Compose stacks directly from **Apps → New deployment** in the web console.

## Upgrading

- **Linux VPS:**
  ```bash
  platformd upgrade --check
  curl -fsSL https://raw.githubusercontent.com/elskow/platformd/main/scripts/install.sh | sudo bash -s -- --upgrade
  ```
- **NixOS:** `nix flake update && sudo nixos-rebuild switch`

## Documentation

- [Installation & Dependencies](docs/installation.md)
- [NixOS Module Reference](docs/nixos.md)
- [Ingress & TLS (`public` vs `tunnel`)](docs/ingress-tls.md)
- [White-Labeling & Branding](docs/branding.md)

## License

[MIT](LICENSE)
