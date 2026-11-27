# platformd admin UI visual refresh — light theme, sidebar layout

## Context

The admin console (`platformd/crates/platformd/templates/*.html`, askama server-rendered, served by the hand-rolled HTTP server in `src/http/server.rs`) looks plain: unstyled bare tables, tiny top nav, default gray, no status affordances, plain buttons. User chose: **light minimal theme** (white surfaces, subtle borders, colored status badges; keeps `prefers-color-scheme` dark working as a secondary refinement) and **sidebar navigation on desktop** collapsing to a top bar on mobile. No JS frameworks, no build step, no new dependencies: all changes are HTML/CSS inside the existing templates, staying server-rendered and self-contained (inline `<style>` in the layout, as today).

End state: every page (dashboard, apps, app form, env, backups, users, audit, account, error, login/setup/register) uses a shared refreshed design system — sidebar shell, page headers, card-wrapped tables, pill status badges for workload lifecycle, styled forms and buttons — with the existing responsive stacked-table behavior and all template structural contracts (data-labels, data-lifecycle, CSRF hidden inputs, aria-current) preserved.

## Approach

### Step 1 — Design tokens + sidebar shell in `layout.html`

Rewrite the `<style>` block in `platformd/crates/platformd/templates/layout.html` with a token-based stylesheet, and restructure the header into a sidebar. Keep the existing style *structure* (one inline block, `:root` custom properties, media query at the bottom) — do not introduce a separate CSS file (the HTTP server in `src/http/server.rs` has no static-file route; adding one is out of scope).

Tokens (`--bg`, `--surface`, `--border`, `--fg`, `--muted`, `--accent`, `--success`, `--warning`, `--danger`, `--radius`, `--shadow`, `--font`): light values in `:root`, dark overrides in `@media (prefers-color-scheme: dark)`. Light default chosen by user; dark mode stays correct because every color references a token.

Layout shell:
- `<body>` becomes a grid: `grid-template-columns: 220px 1fr` on desktop.
- The current `header.bar` becomes `aside.sidebar`: brand at top ("platformd"), then `nav` with the existing link set and unchanged `aria-current="page"` logic and `{% if can_operate %}`-style conditionals verbatim, then the viewer name + sign-out form pinned to the bottom via `margin-top: auto`.
- Below ~800px: grid collapses to a single column; sidebar becomes a horizontal top bar, nav scrolls horizontally; keep the existing 44px tap-target rules and the stacked-table (`td::before { content: attr(data-label) }`) media block, adapted to the new shell.
- Add a `Page header` pattern used by every `{% block content %}`: `<div class="page-head"><h1>…</h1><div class="page-head-actions">…</div></div>` — h1 left, primary action (e.g. "Add a workload", "Reconcile now") right.
- Table card: `table` sits inside `<div class="card">` (white surface, 1px `--border`, `--radius`, subtle `--shadow`); rows keep the current `data-label` contract and mobile stacking untouched in behavior.

### Step 2 — Dashboard status affordances (`dashboard.html`)

- Replace plain text state cell with a colored pill: `<td class="state"><span class="badge badge-{{ workload.lifecycle }}">{{ workload.lifecycle }}</span></td>`. Pill colors keyed off the existing `data-lifecycle` values (`unconfigured` gray, `asleep` neutral/muted, `waking` amber/`--warning`, `running` green/`--success`, `failed` red/`--danger`). The `data-lifecycle` attribute on `<tr>` stays (test `platformd/crates/platformd/tests/dashboard.rs:77` asserts `data-lifecycle="failed"`).
- Show the remedy ("Next step") as an inline warning strip `<span class="remedy">…</span>` when non-empty, instead of a bare muted cell.
- Move "Reconcile now" into the page-head actions area; keep form action `/reconcile` and CSRF hidden input exactly.
- Empty state ("No workloads declared…") becomes a styled empty card.
- Footer line (`generation N · refreshes every Ns`) becomes muted small text below the card.

### Step 3 — Buttons, forms, inputs

In `layout.html`'s stylesheet (used by every extending page):
- Primary `button`: filled `--accent` background, white text, `--radius`, hover shade. `button.danger` keeps red text/border; `button.plain` stays an underlined link-style (sign out).
- `input`, `select`, `textarea`: white `--surface` background, 1px `--border`, `--radius`, focus ring `outline: 2px solid --accent` (keep `:focus-visible` where it already exists); keep `min-height: 40px` mobile rule.
- `fieldset`/`legend`: card sections with the legend as a small caps heading; the app form's grouped fieldsets (Basics, Limits, Env file, Volumes, Backups in `app_form.html`) need no template change — they inherit the new look.
- `form.inline`, `td.actions`, `tr[data-disabled]` behaviors unchanged.

### Step 4 — Remaining pages (template text only, no Rust changes)

- `apps.html`: page head with "Add a workload" button; table in card; workload name cell as a semibold link-style text; profile/port as small muted text; Edit/Env actions as quiet buttons (same hrefs `/apps/{{ app.name }}/edit` and `/apps/{{ app.name }}/env`).
- `backups.html`: same card treatment; "Back up now" as primary button; the long empty-state paragraph styled as an empty-state card.
- `users.html`: role select + Set, password reset, Enable/Disable, Delete keep their exact form actions; Delete as `danger` button; disabled rows keep `data-disabled` dimming; "Create a user" form becomes a card section under the table.
- `audit.html`: table card; `When`/`Detail` muted; action names rendered as mono-spaced `<code>` pills for scannability.
- `account.html`, `app_env.html`, `error.html`: card wrapping, consistent headings, same form actions.
- `auth_form.html` (standalone, not extending layout): restyle with the same tokens — centered card on `--bg`, filled accent submit button, same field names (`username`, `password`, `confirm`, `next`) and `{{ form_action }}` contract. Keep `button span { color: Canvas }` trick or replace with explicit white text on accent.

No changes to any `#[derive(Template)]` struct fields in `src/api/*.rs` / `src/http/users_view.rs` — the new markup uses only fields already passed (viewer, csrf, can_* flags, lifecycle, remedy, etc.).

### Step 5 — Verification of mobile stacking

The existing media-query stacking (table → stacked records, `thead` hidden, `data-label` shown) must keep working under the sidebar shell; carry it into the new stylesheet at the same ~700px breakpoint, with the sidebar collapse at ~800px.

## Critical files & anchors

- `platformd/crates/platformd/templates/layout.html` — the whole design system lives here (tokens, sidebar shell, buttons, tables, cards, media queries); every other page inherits it.
- `platformd/crates/platformd/templates/dashboard.html` — status badges, remedy strip, reconcile button relocation; the page in the screenshot.
- `platformd/crates/platformd/templates/auth_form.html` — standalone stylesheet that must be rewritten with the same tokens (it does not extend layout).
- `platformd/crates/platformd/tests/dashboard.rs` — render tests asserting `data-label="Name"` cells, `data-lifecycle="failed"`, empty-state text "No workloads declared", CSRF markup; keep all these strings intact (badge span wrapping is fine; the asserted substrings must remain literally present).
- `platformd/crates/platformd/src/http/server.rs` — read-only reference: no static-file serving exists, confirming the inline-CSS approach.

## Verification

- `cargo test -p platformd` (from `platformd/`) — the dashboard/users/template render tests (`tests/dashboard.rs`, `tests/appform.rs`, `tests/http.rs`, `tests/regressions.rs`) must pass unchanged, proving the structural template contracts survived.
- New-behavior check (visual): build and run locally with a populated state so the dashboard has at least one `running` and one `failed` workload, then open `http://127.0.0.1:8200/` in a browser (login via the existing auth flow) and confirm: sidebar visible with nav links; workload rows inside a card; state shown as a colored pill (green "running", red "failed"); "Reconcile now" top-right; page still stacks correctly when the window is narrowed below 700px (table rows become labeled records, sidebar becomes a top bar).
- Dark-mode check in the same browser session: toggle system appearance to dark and confirm text/edges remain legible (all colors token-driven).

## Assumptions & contingencies

- Light theme is the designed default; dark mode is derived automatically via `prefers-color-scheme` and kept legible but not hand-tuned to the same polish level.
- No new fonts or web fonts: keep `system-ui` stack (loopback tool, zero external requests).
- If a render test in `tests/dashboard.rs` or `tests/appform.rs` asserts a markup string the redesign must move (e.g. exact `<td data-label=...>` ordering), adjust the template to keep the asserted substring present rather than rewriting the test — the asserted contracts (data-label, data-lifecycle, CSRF, escaping) are behavior, not styling.
