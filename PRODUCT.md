# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

A small team operating one node. Roles observed in the product: owner (administers users, sees audit), operator (declares and changes workloads), viewer (read-only). The primary situation is day-to-day ops on a single VPS: checking health, shipping a workload change, rotating a secret, reviewing who changed what.

## Product Purpose

platformd is the single-node home for scale-to-zero services. The team declares workloads once (web, service, or job, grouped into deployments); the daemon keeps them healthy, sleeps idle ones, and wakes them on first request. Success is a node the team rarely has to think about: declared state converges on its own, and every change is traceable.

## Positioning

The ops surface is a React SPA with a JSON API, embedded into the Rust binary at build time. Desired state remains one plain `apps.yaml` that a reconcile loop converges every 30 seconds. Neighboring self-hosted platforms put state in a database; platformd keeps its state in a human-readable document the console can edit directly.

## Operating Context

- One VPS (prod observed over SSH), systemd user service, reconcile tick polling the local spec.
- Desired state: one local `apps.yaml`; every console change rewrites it atomically and reconciles.
- Runtime observed in-repo: systemd units per workload, container runtime, edge proxy with per-workload subdomains off a configured DNS suffix, owner-only env files, scheduled volume archives, JSON state/snapshot store.
- Deployments group workloads that start and stop together; links between workloads become `NAME_HOST` variables.
- Images must be digest-pinned (`repo/app:tag@sha256:…`); unpinned tags are rejected.
- Terminology used across the UI: workload, deployment, reconcile, generation (internal), route, env file.

## Capabilities and Constraints

- Console capabilities: dashboard (stats, charts, deployments, workloads), workload CRUD with typed per-field errors, one-write deployment wizard, command palette, toasts, user administration with roles, private registry credentials, per-workload log viewer, audit log, backups, per-workload env files, delete confirmations.
- Build pipeline: Vite + TypeScript, React 19, TanStack Query and Router, shadcn components on Radix primitives, and Tailwind v4. Tokens live in a Tailwind `@theme` and are diff-checked against `DESIGN.md`. The bundle is embedded into the `platformd` binary by `build.rs`, so a node deploy is one binary plus a service restart.
- Local config: `apps.yaml` is the source of truth; the console edits it through a validated raw editor and typed forms.
- Single-node scope: one VPS; no clustering or multi-node orchestration.
- Monochrome Linear/Vercel-grade look, explicitly requested by the owner (2026-11-29).
- Undecided: public pricing/licensing (self-hosted, single deployment; nothing published).

## Brand Commitments

- Name: platformd. Console voice established this session: plain, jargon-free ops copy; implementation detail (revisions, generations, poll intervals) stays out of user-facing text.
- Visual identity lives in `docs/DESIGN.md`; init does not define it.

## Evidence on Hand

- Live production node running the console (observed via SSH and screenshots, 2026-11-29).
- Source of truth in-repo: `platformd/crates/platformd/{src,console}`, `docs/DESIGN.md`.
- Absences future work must not fabricate: no customer names, testimonials, benchmarks, uptime figures, or pricing exist. All metrics shown in the UI come from node state at render time.

## Product Principles

1. One node, fully owned: every feature must make sense for a single VPS and a small team.
2. `apps.yaml` is the source of truth: every mutation is written there and audited.
3. One binary: the UI is built by Vite at compile time and embedded in the daemon; no assets to deploy separately.
4. Boring over clever: explicit behavior, reversible actions, confirmations before destruction.
5. Operable by a team: roles, audit trail, and honest empty/error states are features, not polish.

## Accessibility & Inclusion

Established this session and to be preserved: WCAG AA text contrast in light and dark modes, full keyboard operation with visible focus, a command palette driven by arrow keys and Enter, and `prefers-reduced-motion` respected. JavaScript is required: both HTML entries carry a `<noscript>` notice, and every mutation is reachable by keyboard.
