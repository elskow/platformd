# Vendored static assets

The console is a Vite build, embedded into the binary by `src/views/assets.rs` and
served under `/assets/`. The files here are source material, not served paths.

## fonts/InterVariable.woff2

Inter is inlined into `console/src/styles/theme.css` as a base64 data URI, so
the font ships inside the CSS bundle with no extra request. This copy is the
source the URI was generated from; regenerate it by re-encoding this file if
the font is ever updated.

- License: SIL Open Font License 1.1, see `fonts/OFL.txt`. The notice travels
  with the font because the licence requires it, even when the bytes are
  inlined.

There is no htmx and no hand-written console script any more: the SPA owns
every interaction, and `static/` holds no JavaScript.
