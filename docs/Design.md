---
name: platformd Console
description: Monochrome single-node ops console; dense, calm, and fully keyboard-operable.
colors:
  accent: "#0a0a0a"
  accent-dark: "#fafafa"
  accent-fg: "#ffffff"
  accent-fg-dark: "#0a0a0a"
  blue: "#1d4ed8"
  blue-dark: "#93c5fd"
  scrim: "rgba(0, 0, 0, .45)"
  bg: "#fafafa"
  bg-dark: "#000000"
  surface: "#ffffff"
  surface-dark: "#0c0c0d"
  surface-2: "#f4f4f5"
  surface-2-dark: "#141416"
  surface-3: "#ececee"
  surface-3-dark: "#1c1c1f"
  border: "#e5e5e7"
  border-dark: "#232326"
  border-strong: "#d4d4d8"
  border-strong-dark: "#34343a"
  fg: "#0a0a0a"
  fg-dark: "#fafafa"
  fg-2: "#3f3f46"
  fg-2-dark: "#d4d4d8"
  muted: "#71717a"
  muted-dark: "#8b8b93"
  faint: "#73737c"
  faint-dark: "#7e7e89"
  green: "#15803d"
  green-dark: "#4ade80"
  green-soft: "#f0fdf4"
  green-soft-dark: "rgba(74, 222, 128, .1)"
  amber: "#b45309"
  amber-dark: "#fbbf24"
  amber-soft: "#fffbeb"
  amber-soft-dark: "rgba(251, 191, 36, .1)"
  red: "#b91c1c"
  red-dark: "#f87171"
  red-soft: "#fef2f2"
  red-soft-dark: "rgba(248, 113, 113, .1)"
typography:
  display:
    fontFamily: "Inter, ui-sans-serif, system-ui, -apple-system, 'Segoe UI', Roboto, sans-serif"
    fontSize: "24px"
    fontWeight: 600
    lineHeight: 1.15
    letterSpacing: "-0.03em"
  headline:
    fontFamily: "Inter, ui-sans-serif, system-ui, -apple-system, 'Segoe UI', Roboto, sans-serif"
    fontSize: "20px"
    fontWeight: 600
    lineHeight: 1.5
    letterSpacing: "-0.025em"
  title:
    fontFamily: "Inter, ui-sans-serif, system-ui, -apple-system, 'Segoe UI', Roboto, sans-serif"
    fontSize: "13.5px"
    fontWeight: 600
    lineHeight: 1.5
    letterSpacing: "-0.01em"
  body:
    fontFamily: "Inter, ui-sans-serif, system-ui, -apple-system, 'Segoe UI', Roboto, sans-serif"
    fontSize: "13px"
    fontWeight: 400
    lineHeight: 1.5
    fontFeature: "cv02, cv03, cv04, cv11, tnum"
  label:
    fontFamily: "Inter, ui-sans-serif, system-ui, -apple-system, 'Segoe UI', Roboto, sans-serif"
    fontSize: "10.5px"
    fontWeight: 600
    lineHeight: 1.5
    letterSpacing: "0.07em"
  code:
    fontFamily: "ui-monospace, 'SF Mono', 'JetBrains Mono', Menlo, Consolas, monospace"
    fontSize: "12px"
    fontWeight: 400
    lineHeight: 1.5
  headline-mobile:
    fontFamily: "Inter, ui-sans-serif, system-ui, -apple-system, 'Segoe UI', Roboto, sans-serif"
    fontSize: "17px"
    fontWeight: 600
    lineHeight: 1.5
    letterSpacing: "-0.025em"
  body-mobile:
    fontFamily: "Inter, ui-sans-serif, system-ui, -apple-system, 'Segoe UI', Roboto, sans-serif"
    fontSize: "16px"
    fontWeight: 400
    lineHeight: 1.5
rounded:
  radius: "10px"
  radius-sm: "6px"
  radius-xs: "4px"
  round: "999px"
components:
  button-primary:
    backgroundColor: "{colors.accent}"
    textColor: "{colors.accent-fg}"
    rounded: "{rounded.radius-sm}"
    padding: "0 .7rem"
    height: "28px"
  button-ghost:
    backgroundColor: "transparent"
    textColor: "{colors.muted}"
    rounded: "{rounded.radius-sm}"
    padding: "0 .7rem"
    height: "28px"
  button-danger:
    textColor: "{colors.red}"
    rounded: "{rounded.radius-sm}"
    padding: "0 .7rem"
    height: "28px"
  input:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.fg}"
    rounded: "{rounded.radius-sm}"
    padding: ".3rem .55rem"
    height: "30px"
  card:
    backgroundColor: "{colors.surface}"
    rounded: "{rounded.radius}"
    padding: ".9rem"
  nav-item:
    textColor: "{colors.fg-2}"
    rounded: "{rounded.radius-sm}"
    height: "30px"
  nav-item-active:
    backgroundColor: "{colors.surface-2}"
    textColor: "{colors.fg}"
    rounded: "{rounded.radius-sm}"
    height: "30px"
  status-dot:
    size: "6px"
    rounded: "999px"
  log-block:
    backgroundColor: "{colors.surface-2}"
    textColor: "{colors.fg}"
    rounded: "{rounded.radius-sm}"
    padding: ".6rem .7rem"
    fontSize: "12px"
---

# Design System: platformd Console

## Overview

**Creative North Star: "The Quiet Console"**

The console is an Operate surface for a team running one node, and it behaves like one: monochrome, dense, and precise, with the tool receding so node state leads. This follows the Linear rule that chrome must not compete for attention it hasn't earned — the sidebar sits dimmer than the content, icons stay small and purposeful, and structure is felt through hairlines and tonal steps rather than seen. Color discipline follows the Vercel/Geist example: a high-contrast accessible system where a single blue serves links, green/amber/red speak only for state, and everything else is neutral gray. Inter ships embedded — a variable WOFF2 inlined at first paint with its OFL license beside the source — so the stack renders identically everywhere without a toolchain.

The mood is calm and exact: a night-shift tool that never shouts. Tabular numerals make every number comparable at a glance, status dots compress lifecycle to a glanceable glyph, and motion is capped at 120ms over the shared easing (opacity, background, border, color, transform), fully gated on `prefers-reduced-motion`. Every control works without JavaScript; enhancement layers (polling, palette, toasts, hamburger) degrade to native behavior.

**Key Characteristics:**

- Monochrome core with one link blue and three status colors, nothing else.
- Dense 13px base with tabular figures throughout.
- Flat tonal surfaces; shadows exist only under floating layers.
- Hairline borders and 10/6px radii; no pills, no glass, no gradients.
- Fully keyboard-operable with visible focus and reduced-motion support.

## Colors

A near-black/white monochrome ramp with one functional blue and three semantic states, mirrored across light and dark system themes.

### Primary

- **Signal Ink** (#0a0a0a, #fafafa in dark): primary buttons, the brand mark, and the strongest text. It inverts per theme so the primary action is always the darkest (or lightest) thing on screen.

### Secondary

- **Link Blue** (#1d4ed8, #93c5fd in dark): content links only — workload names, URLs, in-table navigation. Never used for buttons, chrome, or decoration.

### Status

- **Status Green** (#15803d, #4ade80 in dark): running/healthy states and success toasts, with `green-soft` washes behind them.
- **Status Amber** (#b45309, #fbbf24 in dark): waking/unconfigured/partial states and warning toasts, with `amber-soft` washes.
- **Status Red** (#b91c1c, #f87171 in dark): failed states, errors, destructive actions, and error toasts, with `red-soft` washes.

### Neutral

- **Base** (`bg`, #fafafa / #000000): app background behind everything.
- **Surface** (`surface`, #ffffff / #0c0c0d): cards, sidebar, inputs, dialogs.
- **Surface Alt** (`surface-2`, #f4f4f5 / #141416): hover fills, code chips, active nav, meter tracks.
- **Surface Deep** (`surface-3`, #ececee / #1c1c1f): avatars, meter fills, deepest wells.
- **Border** (`border`, #e5e5e7 / #232326): hairlines between and around surfaces.
- **Border Strong** (`border-strong`, #d4d4d8 / #34343a): input strokes and emphasis borders.
- **Primary Text** (`fg`, #0a0a0a / #fafafa): headings and body.
- **Secondary Text** (`fg-2`, #3f3f46 / #d4d4d8): nav labels, table links, code text.
- **Muted Text** (`muted`, #71717a / #8b8b93): hints, meta, footers. Passes AA against both backgrounds.
- **Faint Text** (`faint`, #73737c / #7e7e89): micro-labels, placeholders, chart axes. Tuned to pass AA (4.5+) in both modes.
- **Scrim** (`scrim`, rgba(0, 0, 0, .45) both modes): the modal overlay veil behind the palette.

### Named Rules

**The No Decoration Rule.** Color appears only as blue links, status states, and monochrome surfaces. No decorative color anywhere, confirmed as an explicit anti-reference.

## Typography

**Display:** Inter 24px/600/-0.03em with tabular figures, reserved for stat numerals.
**Body Font:** Inter (with ui-sans-serif, system-ui, -apple-system, Segoe UI, Roboto fallback)
**Label/Mono Font:** ui-monospace, SF Mono, JetBrains Mono, Menlo, Consolas

**Character:** A Geist-like neo-grotesque voice with zero font downloads: system stacks only, tight tracking on headings, uppercase micro-labels for structure, and tabular figures so every stat, table, and meter lines up.

### Hierarchy

- **Display** (600, 24px, 1.15, -.03em, tabular): stat numerals only.
- **Title** (600, 13.5px, 1.5): section headings (`Deployments`, `Workloads`).
- **Body** (400, 13px, 1.5): everything else; tabular numerals plus Inter stylistic sets cv02/cv03/cv04/cv11.
- **Label** (600, 10.5px, 1.5, .07em, uppercase): nav groups, table headers, section heads, chart axes.
- **Code** (400, 12px mono; 11.5px inside chips): URLs, ports, paths, digests, card meta.
- **Auth variant**: the standalone auth card sets a compact 15px title, intentional at its 24rem width.

### Named Rules

**The Tabular Rule.** Every numeral in stats, tables, meters, and footers renders tabular. Proportional figures never appear next to data.

## Layout

A 224px sticky sidebar (100vh, own scroll) beside a content column capped at 62rem with clamped padding. Density is the point: 13px base, 1rem section rhythm, .9rem card padding, .62/.9rem table rows. Responsive behavior: at 820px the sidebar becomes a sticky top strip with a hamburger menu (full nav labels return inside the open menu; without JS the strip stays scrollable with all links reachable), inputs grow to 16px/38px against iOS focus zoom, and touch targets go 36px; at 720px tables become labeled cards and all grids collapse to one column; the standalone auth page adapts at 480px.

## Elevation & Depth

Flat and tonal: depth comes from surface steps (bg → surface → surface-2 → surface-3), never from ambient shadow. Dark mode carries zero resting shadow at all.

### Shadow Vocabulary

- **Card rest** (`box-shadow: 0 1px 2px rgba(9, 9, 11, .04)`): cards and sections in light mode only.
- **Floating pop** (`box-shadow: 0 12px 32px -12px rgba(9, 9, 11, .22)`, `rgba(0, 0, 0, .8)` in dark): the command palette, toasts, and modal dialogs.

### Named Rules

**Shadows Only Under Floating Layers.** If it doesn't float above the page, it gets tone, not shadow.

## Shapes

Rectangular discipline: 10px radii on cards, sections, and dialogs; 6px on buttons, inputs, chips, and nav items; 4px on code chips and kbd; 999px reserved for status dots and avatars. Borders are 1px hairlines (`border`, `border-strong` for inputs). Nothing is pill-shaped; nothing is clipped or angled.

## Components

### Buttons

Restrained rectangles that invert with the theme. Shape 6px, 12.5px/500, 28px tall (36px touch). Primary is Signal Ink with inverted text; ghost is transparent muted text; danger is red text with a red-tinted border. Small variant runs 24px/11.5px; icon-only is a labeled square. Hover shifts background/border/color over 120ms; focus is a 2px ring.

### Cards / Containers

- **Corner Style:** 10px, overflow hidden.
- **Background:** surface, with surface-2 hover on table rows.
- **Shadow Strategy:** card-rest shadow in light, none in dark (see Elevation).
- **Border:** 1px hairline.
- **Internal Padding:** .9rem body; .65/.9rem head with 12.5px title + mono muted meta.

### Inputs / Fields

Surface fill, strong-border stroke, 6px radius, 30px tall (38px/16px type on touch). Focus swaps nothing structural: a 2px foreground outline at 1px offset. Errors color the border red and hang an 11.5px red message under the field; the form banner is reserved for whole-form failures.

### Navigation

Sidebar links run 30px with 14px glyphs and 13px labels; hover and current page share the surface-2 fill, with the current glyph at full opacity. Mobile collapses to a hamburger opening a labeled vertical menu; the palette trigger sits in the bar. Breadcrumb-free: one level, always visible.

### Tables

10.5px uppercase faint headers over 12.5px rows with tabular numerals and hover fill. Links stay blue and unadorned until hover. At 720px and below, tables become labeled cards with the actions row pinned last.

### Status dots

A 6px dot plus 12px label compresses six lifecycles: green running, amber waking/unconfigured/partial, red failed, muted asleep/stopped. The waking pulse (1.2s opacity loop) is the only looping animation in the system and switches off under reduced motion.

### Toasts

Fixed bottom-right stack with live-region semantics. Surface fill, status-tinted border, pop shadow, 6s autodismiss plus close button; the offline toast persists until recovery. Server code passes plain notice/error strings; markup stays identical everywhere.

### Palette (signature)

The command palette is the console's signature interaction: a modal jump-to opened by Cmd/Ctrl+K or the sidebar trigger, with debounced substring search over workloads, deployments, and pages. Full keyboard model (arrows, Enter, Esc, focus trap), listbox semantics, results dim while a request is in flight.

### Empty states

Dashed surface cards naming the cause, one explanatory line, and exactly one action: a 26px relevant glyph, a title, a hint, and the button that fills the state.

## Do's and Don'ts

Concrete guardrails grounded in the implementation. Values are exact where established.

### Do:

- **Do** keep blue to content links; buttons and chrome stay monochrome.
- **Do** render every numeral tabular, in stats, tables, meters, and footers alike.
- **Do** keep a visible 2px focus ring on every interactive element, including icon-only buttons and palette rows.
- **Do** hold AA contrast (4.5+) for all text in both themes; re-measure after any token change.
- **Do** confirm destruction by name: the dialog asks for the exact name and the button stays disabled until it matches. Never delete, remove, or reset from a single click.
- **Do** give every empty state a cause plus the one action that fills it.
- **Do** keep touch targets at 36px or larger and input type at 16px on coarse viewports.
- **Do** gate all motion on `prefers-reduced-motion` and keep swaps to opacity at ~120ms or less.
- **Do** hold these instead of the old no-JS parity: every mutation is reachable by keyboard; every view has a loading, an empty, and an error state; a `<noscript>` line names the limitation and links to the login page. The console needs JavaScript now, and says so rather than pretending otherwise.

### Don't:

- **Don't** use color beyond blue links, status states, and monochrome surfaces (The No Decoration Rule).
- **Don't** add gradients, glow, glassmorphism, or shadows outside floating layers.
- **Don't** animate layout properties; opacity-only, and never loop except the waking dot.
- **Don't** make anything pill-shaped; radii are 10/6/4px or full-round dots.
- **Don't** ship an icon-only button without an accessible label and a visible-text equivalent nearby or on hover.
- **Don't** use em dashes in UI copy; prefer commas, colons, or short sentences.
- **Don't** invent metrics, testimonials, or claims; every number on screen comes from node state at render time.
