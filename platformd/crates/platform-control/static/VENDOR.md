# Vendored static assets

Served from `static_routes` in `src/handler/router.rs`. No CDN, no build step.

## htmx-2.0.11.min.js

- Version: 2.0.11
- Source URL: https://unpkg.com/htmx.org@2.0.11/dist/htmx.min.js
- sha256: d6fdc75f204e6bdefa99b69bf1e6d4ac69b8a364f77929f45c13476b4000f717
- License: BSD-2-Clause (bigskysoftware/htmx)
- Served immutable. The version lives in the filename: bumping htmx means a new
  filename plus matching `STATIC_HTMX`, route, and script tag, so cached copies
  never go stale.

## console-v2.js

Hand-written console interactions: meta-refresh handoff, command palette,
toast dismissal, mobile menu. No dependency.

- Served with `no-cache` and revalidated every load, so edits ship without a rename.
- The v2 suffix busts the immutable-cached `/static/console.js` shipped before
  cache versioning existed. Do not rename again without reason.
