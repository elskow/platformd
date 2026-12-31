# NixOS Module (`services.platformd`)

`platformd` ships a first-class NixOS module exported as `nixosModules.default` (and `nixosModules.platformd`) from the repository flake.

## Minimal Example (`public` mode, certbot default)

By default `platformd` uses `certbot` with its config under `/etc/letsencrypt`; no ACME option is required.

```nix
{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    platformd.url = "github:elskow/platformd";
  };

  outputs = { nixpkgs, platformd, ... }: {
    nixosConfigurations.host = nixpkgs.lib.nixosSystem {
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
              openFirewall = true;
            };
            branding = {
              name = "Acme Cloud";
              rootMode = "login";
            };
          };
        }
      ];
    };
  };
}
```

## External ACME Certificates (`enableACME = true`)

Setting `ingress.enableACME = true` selects `tls_mode = "external"` and passes `--acme-dir /var/lib/acme`. It requires `ingress.acmeEmail` and expects pre-provisioned certificates at `/var/lib/acme/<host>/fullchain.pem` and `/var/lib/acme/<host>/key.pem` (for example produced by `security.acme.certs."apps.example.com"` or another ACME client); platform-nginx validates them but does not renew them. Leave `enableACME = false` (the default) to let platform-nginx's background certbot worker issue and renew per-host certificates under `/etc/letsencrypt`.

## Cloudflare Tunnel Mode

```nix
services.platformd = {
  enable = true;
  domain = "apps.example.com";
  consoleHost = "console.example.com";
  ingress = {
    mode = "tunnel";
    enableACME = false;
    openFirewall = false;
  };
};
```

## Key Options

- `enable`: Enables the `platformd` user (with `linger = true` and `subUidRanges`/`subGidRanges`), rootless Podman, Nginx include wiring, `platform-nginx.service`, and user `platformd.service`.
- `mutableSettings` (default `true`): Seeds `config.toml` on first boot if missing so live edits from `/admin/settings` persist. Set to `false` to symlink an immutable Nix-store config file.
- `nixBuilds.enable` (default `true`): Enables `nix-command` + `flakes` and adds `pkgs.nix` and the user Nix profile to the `platformd` user service `PATH`.
- `ingress.enableACME` (default `false`): Use externally managed ACME certificates under `/var/lib/acme/<host>` (`external` TLS mode) instead of certbot; requires `acmeEmail`. `enableACME = true` does not itself provision certificates.
- `ingress.wildcardCert = { cert = ...; key = "..."; }`: Use a single wildcard certificate covering `*.<domain>` instead of per-host certs. `cert` may be a Nix path/public cert; `key` is a runtime path string (for example `"/etc/ssl/private/wildcard.key"`) readable by `platform-nginx` and is not copied into the Nix store.
- `branding.*`: Declarative defaults for `[branding]` (display name, `rootMode`, logo/favicon/CSS paths, `accentColor`, `supportUrl`, `footerText`, `showPoweredBy`, `errorPagesDir`).
- `settings`: Freeform TOML attrset merged into `config.toml` and the derived `platform-nginx` arguments (e.g. `policy.fleet.budget_mib`, `ingress.mode`, `dns.suffix`, `ingress.console_host`).
- Required host directories: `/etc/nginx`, `/var/www/waking`, `/var/www/acme`, `/var/www/snapshot` (owned by the platformd user for `status.json`), `/run/platform`, and certbot's `/etc/letsencrypt`, `/var/lib/letsencrypt`, `/var/log/letsencrypt`. `platform-nginx` runs with service-path access to `systemctl` (`pkgs.systemd`), `nginx`, `certbot`, and `openssl`; `platformd`'s user service includes `systemctl`, `nginx`, and Nix/profile binaries and writes `status.json` under `/var/www/snapshot`.

## Upgrading on NixOS

```bash
nix flake update
sudo nixos-rebuild switch
```
