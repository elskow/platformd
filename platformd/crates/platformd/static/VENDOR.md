# Vendored static assets

The console is a Vite build, embedded into the binary by `src/views/assets.rs` and
served under `/assets/` via `build.rs` (`include_bytes!`).

## Fonts (Geist Variable & Geist Mono Variable)

Geist Sans Variable and Geist Mono Variable are bundled from
`@fontsource-variable/geist` and `@fontsource-variable/geist-mono` inside
`console/package.json`. Vite emits the `.woff2` files flat into
`console/dist/assets/`, and `build.rs` embeds them directly into the Rust binary
with no external CDN requests.

- License: SIL Open Font License 1.1, see `fonts/OFL.txt`.

There is no htmx and no handwritten console script anymore: the SPA owns
every interaction, and `static/` holds no JavaScript.
