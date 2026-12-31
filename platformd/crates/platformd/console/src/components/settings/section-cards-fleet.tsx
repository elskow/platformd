import { Broom, Cpu, HardDrives, LockSimple, Warning } from "@phosphor-icons/react";

import type { FleetUsage, HostConfigSummary, NixGcStatus } from "@/api/settings";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  NumberField,
  SectionCard,
  ToggleRow,
  formatBytes,
  formatDuration,
  type SectionProps,
} from "./section-cards";

export function FleetSection({
  draft,
  errors,
  disabled,
  dirty,
  usage,
  update,
}: SectionProps & { usage: FleetUsage }) {
  return (
    <SectionCard
      id="settings-fleet"
      dirty={dirty}
      icon={<HardDrives aria-hidden="true" className="size-4 text-muted" />}
      title="Fleet & Project Quotas"
      badge={
        <span className="font-mono text-[12px] tabular-nums text-faint">
          {usage.budget_mib_used} / {draft.fleet.budget_mib} MiB · {usage.apps} / {draft.fleet.max_apps} apps
        </span>
      }
    >
      <div className="grid grid-cols-1 gap-x-5 gap-y-4 sm:grid-cols-3">
        <NumberField
          id="settings-max-apps"
          label="Max apps"
          value={draft.fleet.max_apps}
          min={1}
          max={256}
          hint="Maximum components across local apps and projects."
          error={errors["fleet.max_apps"]}
          disabled={disabled}
          onChange={(value) => update((prev) => ({ ...prev, fleet: { ...prev.fleet, max_apps: value } }))}
        />
        <NumberField
          id="settings-budget-mib"
          label="Fleet budget (MiB)"
          value={draft.fleet.budget_mib}
          min={64}
          max={1_048_576}
          hint="Total memory budget including per-kind overhead."
          error={errors["fleet.budget_mib"]}
          disabled={disabled}
          onChange={(value) => update((prev) => ({ ...prev, fleet: { ...prev.fleet, budget_mib: value } }))}
        />
        <NumberField
          id="settings-warm-after"
          label="Warm sleep delay (s)"
          value={draft.fleet.warm_after_secs}
          min={10}
          max={86_400}
          formatted={formatDuration(draft.fleet.warm_after_secs)}
          hint="Idle seconds before freezing web workloads."
          error={errors["fleet.warm_after_secs"]}
          disabled={disabled}
          onChange={(value) => update((prev) => ({ ...prev, fleet: { ...prev.fleet, warm_after_secs: value } }))}
        />
        <NumberField
          id="settings-default-quota-mib"
          label="Default project quota (MiB)"
          value={draft.fleet.default_quota_mib}
          min={32}
          max={draft.fleet.budget_mib}
          hint="Default reserved memory for projects without an explicit quota."
          error={errors["fleet.default_quota_mib"]}
          disabled={disabled}
          onChange={(value) => update((prev) => ({ ...prev, fleet: { ...prev.fleet, default_quota_mib: value } }))}
        />
        <NumberField
          id="settings-default-quota-apps"
          label="Default project quota (apps)"
          value={draft.fleet.default_quota_apps}
          min={1}
          max={draft.fleet.max_apps}
          hint="Default component slot limit for projects without an explicit quota."
          error={errors["fleet.default_quota_apps"]}
          disabled={disabled}
          onChange={(value) => update((prev) => ({ ...prev, fleet: { ...prev.fleet, default_quota_apps: value } }))}
        />
      </div>
    </SectionCard>
  );
}

export function BuildsSection({ draft, errors, disabled, dirty, update }: SectionProps) {
  return (
    <SectionCard
      id="settings-builds"
      dirty={dirty}
      icon={<Cpu aria-hidden="true" className="size-4 text-muted" />}
      title="Nix Builds"
    >
      <div className="grid grid-cols-1 gap-x-5 gap-y-4 sm:grid-cols-3">
        <NumberField
          id="settings-poll-interval"
          label="Project sync interval (s)"
          value={draft.projects.poll_interval_secs}
          min={60}
          max={3_600}
          formatted={formatDuration(draft.projects.poll_interval_secs)}
          hint="Polling cadence for connected repositories."
          error={errors["projects.poll_interval_secs"]}
          disabled={disabled}
          onChange={(value) => update((prev) => ({ ...prev, projects: { ...prev.projects, poll_interval_secs: value } }))}
        />

        <NumberField
          id="settings-nix-timeout"
          label="Nix eval timeout (s)"
          value={draft.projects.nix_timeout_secs}
          min={10}
          max={3_600}
          formatted={formatDuration(draft.projects.nix_timeout_secs)}
          hint="Max duration for flake metadata and contract eval."
          error={errors["projects.nix_timeout_secs"]}
          disabled={disabled}
          onChange={(value) => update((prev) => ({ ...prev, projects: { ...prev.projects, nix_timeout_secs: value } }))}
        />
        <NumberField
          id="settings-build-timeout"
          label="Nix build timeout (s)"
          value={draft.projects.build_timeout_secs}
          min={30}
          max={7_200}
          formatted={formatDuration(draft.projects.build_timeout_secs)}
          hint="Hard timeout per component build and Podman import."
          error={errors["projects.build_timeout_secs"]}
          disabled={disabled}
          onChange={(value) => update((prev) => ({ ...prev, projects: { ...prev.projects, build_timeout_secs: value } }))}
        />
        <NumberField
          id="settings-build-log-bytes"
          label="Max build log bytes"
          value={draft.projects.max_build_log_bytes}
          min={4_096}
          max={16_777_216}
          formatted={formatBytes(draft.projects.max_build_log_bytes)}
          hint="Ring buffer cap per build log."
          error={errors["projects.max_build_log_bytes"]}
          disabled={disabled}
          onChange={(value) => update((prev) => ({ ...prev, projects: { ...prev.projects, max_build_log_bytes: value } }))}
        />
        <NumberField
          id="settings-build-max-jobs"
          label="Nix max-jobs"
          value={draft.projects.build_max_jobs}
          min={1}
          max={16}
          hint="Parallel derivations per nix build."
          error={errors["projects.build_max_jobs"]}
          disabled={disabled}
          onChange={(value) => update((prev) => ({ ...prev, projects: { ...prev.projects, build_max_jobs: value } }))}
        />
        <NumberField
          id="settings-build-cores"
          label="Nix cores per job"
          value={draft.projects.build_cores}
          min={1}
          max={64}
          hint="CPU cores granted to each derivation."
          error={errors["projects.build_cores"]}
          disabled={disabled}
          onChange={(value) => update((prev) => ({ ...prev, projects: { ...prev.projects, build_cores: value } }))}
        />
        <NumberField
          id="settings-build-mem"
          label="Build memory cap (MiB)"
          value={draft.projects.build_mem_mib}
          min={0}
          max={1_048_576}
          formatted={draft.projects.build_mem_mib === 0 ? "unlimited" : undefined}
          hint="systemd scope MemoryMax (0 = unlimited, or 128–1,048,576 MiB)."
          error={errors["projects.build_mem_mib"]}
          disabled={disabled}
          onChange={(value) => update((prev) => ({ ...prev, projects: { ...prev.projects, build_mem_mib: value } }))}
        />
        <NumberField
          id="settings-build-cpu"
          label="Build CPU quota (%)"
          value={draft.projects.build_cpu_percent}
          min={0}
          max={6_400}
          formatted={draft.projects.build_cpu_percent === 0 ? "unlimited" : undefined}
          hint="systemd scope CPUQuota (100 = 1 core, 0 = unlimited)."
          error={errors["projects.build_cpu_percent"]}
          disabled={disabled}
          onChange={(value) => update((prev) => ({ ...prev, projects: { ...prev.projects, build_cpu_percent: value } }))}
        />
      </div>

      <div className="rounded-control border border-border bg-surface-2/30 p-3">
        <ToggleRow
          id="settings-allow-ifd"
          checked={draft.projects.allow_ifd}
          disabled={disabled}
          label="Allow Import From Derivation (IFD) during builds"
          hint="Flake evaluation always keeps IFD disabled. Enabling this applies only to nix build."
          onChange={(checked) => update((prev) => ({ ...prev, projects: { ...prev.projects, allow_ifd: checked } }))}
        />
        {draft.projects.allow_ifd ? (
          <div
            role="alert"
            className="mt-2.5 flex items-start gap-2 rounded-control border border-amber-border bg-amber-soft px-3 py-2 text-[12px] leading-relaxed text-amber"
          >
            <Warning aria-hidden="true" className="mt-0.5 size-4 shrink-0" />
            <span>
              Security warning: enabling IFD allows flake builds to execute arbitrary derivations during evaluation.
              Only enable this for repositories you fully trust.
            </span>
          </div>
        ) : null}
      </div>
    </SectionCard>
  );
}

function formatGcStatus(status: string): { label: string; variant: "green" | "amber" | "red" | "neutral" } {
  switch (status) {
    case "collected":
      return { label: "Collected", variant: "green" };
    case "permission_denied":
      return { label: "Permission denied", variant: "amber" };
    case "unavailable":
      return { label: "Unavailable", variant: "neutral" };
    case "failed":
      return { label: "Failed", variant: "red" };
    default:
      return { label: status, variant: "neutral" };
  }
}

export function RetentionSection({
  draft,
  errors,
  disabled,
  dirty,
  nixGc,
  gcPending,
  onTriggerGc,
  update,
}: SectionProps & { nixGc: NixGcStatus; gcPending: boolean; onTriggerGc: () => void }) {
  const busy = nixGc.running || nixGc.queued || gcPending;
  const last = nixGc.last;
  const statusInfo = last ? formatGcStatus(last.status) : null;

  return (
    <SectionCard
      id="settings-cleanup"
      dirty={dirty}
      icon={<Broom aria-hidden="true" className="size-4 text-muted" />}
      title="Cleanup & Nix GC"
    >
      <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
        <ToggleRow
          id="settings-retention-images"
          checked={draft.retention.images}
          disabled={disabled}
          label="Prune Podman images"
          hint="Remove unreferenced managed and local build images after reconcile."
          onChange={(checked) => update((prev) => ({ ...prev, retention: { ...prev.retention, images: checked } }))}
        />
        <ToggleRow
          id="settings-retention-data"
          checked={draft.retention.data}
          disabled={disabled}
          label="Prune retired app data"
          hint="Clean up env files and backup directories for removed apps."
          onChange={(checked) => update((prev) => ({ ...prev, retention: { ...prev.retention, data: checked } }))}
        />
        <ToggleRow
          id="settings-retention-nix"
          checked={draft.retention.nix}
          disabled={disabled}
          label="Scheduled Nix GC"
          hint="Periodically run nix store gc and prune stale tarball/eval caches."
          onChange={(checked) => update((prev) => ({ ...prev, retention: { ...prev.retention, nix: checked } }))}
        />
      </div>

      <div className="grid grid-cols-1 gap-x-5 gap-y-4 sm:grid-cols-2">
        <NumberField
          id="settings-gc-interval"
          label="Nix GC interval (s)"
          value={draft.retention.nix_gc_interval_secs}
          min={300}
          max={2_592_000}
          formatted={formatDuration(draft.retention.nix_gc_interval_secs)}
          hint="Minimum seconds between scheduled GC runs (default 86,400 = 24h)."
          error={errors["retention.nix_gc_interval_secs"]}
          disabled={disabled}
          onChange={(value) =>
            update((prev) => ({ ...prev, retention: { ...prev.retention, nix_gc_interval_secs: value } }))
          }
        />
        <NumberField
          id="settings-gc-max-mib"
          label="Nix GC max target (MiB)"
          value={draft.retention.nix_gc_max_mib}
          min={0}
          max={10_485_760}
          formatted={draft.retention.nix_gc_max_mib === 0 ? "full GC" : undefined}
          hint="Pass --max to nix store gc (0 = collect all unreferenced paths)."
          error={errors["retention.nix_gc_max_mib"]}
          disabled={disabled}
          onChange={(value) => update((prev) => ({ ...prev, retention: { ...prev.retention, nix_gc_max_mib: value } }))}
        />
      </div>

      <div className="flex flex-wrap items-center justify-between gap-3 rounded-control border border-border bg-surface-2/30 px-3.5 py-2.5">
        <div className="min-w-0 text-[12px]">
          <div className="flex flex-wrap items-center gap-2">
            <span className="font-medium text-fg">Nix GC status</span>
            {nixGc.running ? (
              <Badge variant="amber">Running</Badge>
            ) : nixGc.queued ? (
              <Badge variant="neutral">Queued</Badge>
            ) : statusInfo ? (
              <Badge variant={statusInfo.variant}>{statusInfo.label}</Badge>
            ) : (
              <Badge variant="neutral">Never run</Badge>
            )}
            {last ? (
              <span className="font-mono text-[11px] text-faint">
                {new Date(last.ran_at * 1000).toLocaleString()} · {last.cache_files_removed} cache files removed
              </span>
            ) : null}
          </div>
          {last?.detail ? <p className="m-0 mt-1 font-mono text-[11px] text-muted">{last.detail}</p> : null}
        </div>
        <Button type="button" size="sm" disabled={busy} onClick={onTriggerGc}>
          {busy ? "Running…" : "Run Nix GC now"}
        </Button>
      </div>
    </SectionCard>
  );
}

export function HostInfoSection({ host }: { host: HostConfigSummary }) {
  const rows: Array<[string, string]> = [
    ["config.toml", host.config_path],
    ["API bind", host.api_bind],
    ["apps.yaml path", host.spec_path],
    ["manage_systemd", String(host.manage_systemd)],
    ["secure_cookies", String(host.secure_cookies)],
    ["nix_bin", host.nix_bin],
    ["podman_bin", host.podman_bin],
    ["max_connections", String(host.max_connections)],
    ["max_contract_bytes", formatBytes(host.max_contract_bytes)],
  ];
  return (
    <SectionCard
      id="settings-host"
      icon={<LockSimple aria-hidden="true" className="size-4 text-muted" />}
      title="Host configuration (read-only)"
      badge={
        <Badge variant={host.config_writable ? "green" : "amber"}>
          {host.config_writable ? "Writable" : "Read-only"}
        </Badge>
      }
    >
      <p className="m-0 text-[12px] text-muted">
        Bootstrap paths, binaries, and listener settings stay host-only in <code className="font-mono text-fg-2">config.toml</code>{" "}
        and require a restart to change.
      </p>
      <dl className="m-0 grid grid-cols-1 gap-x-6 gap-y-2.5 sm:grid-cols-2 lg:grid-cols-3">
        {rows.map(([label, val]) => (
          <div key={label} className="min-w-0">
            <dt className="text-[11px] uppercase tracking-[0.04em] text-faint">{label}</dt>
            <dd className="m-0 truncate font-mono text-[12px] text-fg">{val}</dd>
          </div>
        ))}
      </dl>
    </SectionCard>
  );
}
