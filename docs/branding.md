# White-Labeling & Branding

Every visible brand element in `platformd` can be customized live from **Settings → Branding** or declaratively via `[branding]` in `config.toml`.

## Configuration Reference

```toml
[branding]
name = "Acme Cloud"
root_mode = "login" # "landing" | "login" | "custom"
custom_landing_path = "/var/lib/platformd/custom/landing.html"
# custom_landing_url = "https://acme.example.com"
logo_path = ""
favicon_path = ""
accent_color = "#2563eb"
custom_css_path = ""
support_url = "https://acme.example.com/support"
footer_text = "Internal developer platform"
show_powered_by = false
error_pages_dir = "/var/lib/platformd/custom/pages"
```

## Root Page (`/`) Modes

- **`landing`** (default): serves the built-in `platformd` landing page to unauthenticated visitors.
- **`login`**: redirects unauthenticated visitors straight to `/auth/login` (or `/auth/setup` before the first owner exists).
- **`custom`**: serves your local HTML file (`custom_landing_path`, max 512 KiB) or redirects to `custom_landing_url`.

Signed-in users visiting `/` always go straight to the Console Dashboard.

## Assets & Styling

- **Logo:** Upload SVG, PNG, or WebP (max 512 KiB) directly in **Settings → Branding**. Served safely at `/api/branding/logo` with `nosniff` and restrictive SVG CSP.
- **Favicon:** Upload ICO, SVG, or PNG (max 128 KiB). Overrides `/favicon.svg` and `/favicon.ico`.
- **Accent Color:** Strict `#RRGGBB` hex color applied to primary actions across the Console, Auth, and Landing pages.
- **Custom CSS:** Point `custom_css_path` at a local CSS file (max 512 KiB) served at `/api/branding/custom.css`.

 ## File Path Restrictions

Local branding paths (`custom_landing_path`, `custom_css_path`, `error_pages_dir`, `logo_path`, `favicon_path`) must resolve inside the platformd state directory: uploaded assets under `$HOME/branding` and custom files under `$HOME/custom` (default `$HOME` is `/var/lib/platformd`). Paths using `..` or symlinks escaping those roots are rejected by settings validation; copy files into `/var/lib/platformd/custom/` instead of pointing at arbitrary host paths.

## Custom Error & Waking Pages

Built-in Nginx pages (`waking.html`, `404.html`, `500.html`) contain zero hardcoded personal domains and substitute:
- `{{BRAND_NAME}}` — from `branding.name`
- `{{CONSOLE_URL}}` — from `api.public_url` (or `https://<console_host>`)
- `{{SUPPORT_URL}}` — from `branding.support_url` (hidden cleanly when blank)

To completely replace any page, place `waking.html`, `404.html`, and/or `500.html` (max 512 KiB each) inside `branding.error_pages_dir`. **Settings → Branding** shows a green badge for each override file detected on disk.
