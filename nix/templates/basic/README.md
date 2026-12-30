# Basic platformd Project Template

This flake declares only **portable app identity** (`package` / `image`, `kind`, optional container `port`, `links`, and required `env` names). Host-specific limits (`mem`, `cpu`, quotas) and routing live in the platformd Web UI so your repo stays clean and portable.

## Local Workflow

```bash
# Run the primary web component locally with the same PORT and <LINK>_HOST/<LINK>_PORT env vars
SESSION_SECRET=dev nix run .#dev

# Validate the emitted platformd contract JSON
nix flake check

# Build the layered Podman image archive
nix build .#platformd-web-image
```

You can also place local secrets in `.env`; `nix run .#dev` loads `.env` automatically and verifies required variables listed in `env`.

## Deploying to platformd

1. Connect this repository in the platformd console (**Connect repository**).
2. Review the detected components and set per-component memory / CPU limits directly in the UI.
3. Push to the tracked branch — platformd evaluates `.#platformd`, builds `.#platformd-<name>-image`, loads it into Podman, and auto-routes `web` apps at `<app>.<dns-suffix>`.
