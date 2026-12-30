import {
  Broom,
  Cpu,
  Globe,
  HardDrives,
  LockSimple,
  ShieldCheck,
  Warning,
} from "@phosphor-icons/react";
import { useEffect, useState, type ReactNode } from "react";

import type {
  FleetUsage,
  HostConfigSummary,
  NixGcStatus,
  RuntimeSettings,
} from "@/api/settings";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader } from "@/components/ui/card";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { FieldError } from "@/components/field";
import { cn } from "@/lib/utils";

function formatDuration(secs: number): string {
  if (!Number.isFinite(secs) || secs <= 0) return "";
  if (secs % 86_400 === 0) return `${secs / 86_400}d`;
  if (secs % 3_600 === 0) return `${secs / 3_600}h`;
  if (secs >= 3_600) return `${(secs / 3_600).toFixed(1)}h`;
  if (secs % 60 === 0) return `${secs / 60}m`;
  if (secs >= 60) return `${Math.floor(secs / 60)}m ${secs % 60}s`;
  return `${secs}s`;
}

function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "";
  if (bytes >= 1_048_576) return `${(bytes / 1_048_576).toFixed(1)} MiB`;
  if (bytes >= 1_024) return `${Math.round(bytes / 1_024)} KiB`;
  return `${bytes} B`;
}

function SectionCard({
  id,
  icon,
  title,
  dirty = false,
  badge,
  children,
}: {
  id: string;
  icon: ReactNode;
  title: string;
  dirty?: boolean;
  badge?: ReactNode;
  children: ReactNode;
}) {
  return (
    <Card id={id} className="scroll-mt-6 overflow-hidden">
      <CardHeader>
        <div className="flex items-center gap-2">
          {icon}
          <h2 className="m-0 text-[14px] font-semibold tracking-[-0.015em] text-fg">{title}</h2>
          {dirty ? (
            <span className="size-1.5 rounded-full bg-amber" aria-label="Unsaved changes in section" />
          ) : null}
        </div>
        {badge}
      </CardHeader>
      <CardContent className="flex flex-col gap-4 p-4">{children}</CardContent>
    </Card>
  );
}

function NumberField({
  id,
  label,
  value,
  hint,
  error,
  disabled,
  min,
  max,
  formatted,
  onChange,
}: {
  id: string;
  label: string;
  value: number;
  hint: string;
  error?: string;
  disabled: boolean;
  min?: number;
  max?: number;
  formatted?: string;
  onChange: (value: number) => void;
}) {
  const [text, setText] = useState(() => (Number.isFinite(value) ? String(value) : ""));
  const [focused, setFocused] = useState(false);

  useEffect(() => {
    if (!focused) {
      setText(Number.isFinite(value) ? String(value) : "");
    }
  }, [value, focused]);

  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex min-h-4 items-center justify-between gap-2">
        <Label htmlFor={id}>{label}</Label>
        {formatted ? (
          <span className="font-mono text-[11px] leading-none tabular-nums text-muted">{formatted}</span>
        ) : null}
      </div>
      <Input
        id={id}
        type="number"
        min={min}
        max={max}
        disabled={disabled}
        value={text}
        aria-invalid={error ? true : undefined}
        className="font-mono tabular-nums"
        onFocus={() => setFocused(true)}
        onBlur={() => {
          setFocused(false);
          if (text.trim() === "") {
            setText(Number.isFinite(value) ? String(value) : "");
          }
        }}
        onChange={(event) => {
          const raw = event.target.value;
          setText(raw);
          if (raw.trim() === "") return;
          const parsed = Number(raw);
          if (Number.isFinite(parsed)) {
            onChange(Math.trunc(parsed));
          }
        }}
      />
      {error ? <FieldError>{error}</FieldError> : <p className="m-0 text-[12px] text-faint">{hint}</p>}
    </div>
  );
}

function ToggleRow({
  id,
  checked,
  disabled,
  label,
  hint,
  onChange,
}: {
  id: string;
  checked: boolean;
  disabled: boolean;
  label: string;
  hint: string;
  onChange: (checked: boolean) => void;
}) {
  return (
    <div className="flex items-start gap-2.5">
      <Checkbox
        id={id}
        checked={checked}
        disabled={disabled}
        className="mt-0.5"
        onCheckedChange={(value) => onChange(value === true)}
      />
      <div className="min-w-0">
        <Label htmlFor={id} className="cursor-pointer font-medium text-fg">
          {label}
        </Label>
        <p className="m-0 mt-0.5 text-[12px] leading-relaxed text-faint">{hint}</p>
      </div>
    </div>
  );
}

interface SectionProps {
  draft: RuntimeSettings;
  errors: Record<string, string>;
  disabled: boolean;
  dirty?: boolean;
  update: (fn: (prev: RuntimeSettings) => RuntimeSettings) => void;
}

export function DomainSection({ draft, errors, disabled, dirty, update }: SectionProps) {
  const cleanSuffix = draft.dns.suffix.trim().replace(/^\.+|\.+$/g, "");
  const cleanPublicUrl = draft.api.public_url?.trim().replace(/\/+$/, "") || "";
  return (
    <SectionCard
      id="settings-domain"
      dirty={dirty}
      icon={<Globe aria-hidden="true" className="size-4 text-muted" />}
      title="Domain & Public URL"
    >
      <div className="grid grid-cols-1 gap-x-5 gap-y-4 sm:grid-cols-2">
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="settings-dns-suffix">DNS suffix</Label>
          <Input
            id="settings-dns-suffix"
            disabled={disabled}
            value={draft.dns.suffix}
            placeholder="example.com"
            aria-invalid={errors["dns.suffix"] ? true : undefined}
            className="font-mono"
            onChange={(event) => {
              const value = event.target.value;
              update((prev) => ({ ...prev, dns: { suffix: value } }));
            }}
          />
          {errors["dns.suffix"] ? (
            <FieldError>{errors["dns.suffix"]}</FieldError>
          ) : (
            <p className="m-0 text-[12px] text-faint">
              App route preview:{" "}
              <code className="font-mono text-fg-2">
                {cleanSuffix ? `https://my-app.${cleanSuffix}` : "not configured"}
              </code>
            </p>
          )}
        </div>
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="settings-public-url">Public URL</Label>
          <Input
            id="settings-public-url"
            disabled={disabled}
            value={draft.api.public_url ?? ""}
            placeholder="https://platform.example.com"
            aria-invalid={errors["api.public_url"] ? true : undefined}
            className="font-mono"
            onChange={(event) => {
              const value = event.target.value;
              update((prev) => ({
                ...prev,
                api: { ...prev.api, public_url: value === "" ? null : value },
              }));
            }}
          />
          {errors["api.public_url"] ? (
            <FieldError>{errors["api.public_url"]}</FieldError>
          ) : (
            <p className="m-0 text-[12px] text-faint">
              Webhook URL:{" "}
              <code className="font-mono text-fg-2">
                {cleanPublicUrl ? `${cleanPublicUrl}/api/github/webhook` : "unset"}
              </code>
            </p>
          )}
        </div>
      </div>
    </SectionCard>
  );
}

const TTL_PRESETS = [
  { label: "1d", secs: 86_400 },
  { label: "7d (default)", secs: 604_800 },
  { label: "30d", secs: 2_592_000 },
];

export function AccessSection({ draft, errors, disabled, dirty, update }: SectionProps) {
  const [ttlText, setTtlText] = useState(() =>
    draft.api.session_ttl_secs === null ? "" : String(draft.api.session_ttl_secs),
  );
  const [ttlFocused, setTtlFocused] = useState(false);

  useEffect(() => {
    if (!ttlFocused) {
      setTtlText(draft.api.session_ttl_secs === null ? "" : String(draft.api.session_ttl_secs));
    }
  }, [draft.api.session_ttl_secs, ttlFocused]);

  const ttlHuman =
    draft.api.session_ttl_secs === null ? "7d default" : formatDuration(draft.api.session_ttl_secs);

  return (
    <SectionCard
      id="settings-access"
      dirty={dirty}
      icon={<ShieldCheck aria-hidden="true" className="size-4 text-muted" />}
      title="Access & Sessions"
    >
      <ToggleRow
        id="settings-allow-registration"
        checked={draft.api.allow_registration}
        disabled={disabled}
        label="Allow self-service registration"
        hint="When disabled, only an owner can create new user accounts from /admin/users."
        onChange={(checked) => update((prev) => ({ ...prev, api: { ...prev.api, allow_registration: checked } }))}
      />
      <div className="flex max-w-md flex-col gap-1.5">
        <div className="flex min-h-4 items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Label htmlFor="settings-session-ttl">Session TTL (seconds)</Label>
            {ttlHuman ? (
              <span className="font-mono text-[11px] leading-none tabular-nums text-muted">{ttlHuman}</span>
            ) : null}
          </div>
          <div className="flex items-center gap-1">
            {TTL_PRESETS.map((preset) => {
              const active = draft.api.session_ttl_secs === preset.secs;
              return (
                <Button
                  key={preset.secs}
                  type="button"
                  variant="default"
                  size="xs"
                  disabled={disabled}
                  onClick={() => {
                    setTtlText(String(preset.secs));
                    update((prev) => ({ ...prev, api: { ...prev.api, session_ttl_secs: preset.secs } }));
                  }}
                  className={cn("font-mono", active && "border-border-strong bg-surface-2 text-fg")}
                >
                  {preset.label}
                </Button>
              );
            })}
          </div>
        </div>
        <Input
          id="settings-session-ttl"
          type="number"
          min={300}
          max={31_536_000}
          disabled={disabled}
          value={ttlText}
          placeholder="604800 (7 days default)"
          aria-invalid={errors["api.session_ttl_secs"] ? true : undefined}
          className="font-mono tabular-nums"
          onFocus={() => setTtlFocused(true)}
          onBlur={() => setTtlFocused(false)}
          onChange={(event) => {
            const raw = event.target.value;
            setTtlText(raw);
            if (raw.trim() === "") {
              update((prev) => ({ ...prev, api: { ...prev.api, session_ttl_secs: null } }));
              return;
            }
            const parsed = Number(raw);
            if (Number.isFinite(parsed)) {
              update((prev) => ({
                ...prev,
                api: { ...prev.api, session_ttl_secs: Math.trunc(parsed) },
              }));
            }
          }}
        />
        {errors["api.session_ttl_secs"] ? (
          <FieldError>{errors["api.session_ttl_secs"]}</FieldError>
        ) : (
          <p className="m-0 text-[12px] text-faint">Leave blank for the 7-day default (300 to 31,536,000 seconds).</p>
        )}
      </div>
    </SectionCard>
  );
}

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
        <div className="flex flex-wrap items-center gap-1.5">
          <Badge variant="neutral" className="bg-surface font-mono tabular-nums">
            {usage.budget_mib_used} / {draft.fleet.budget_mib} MiB
          </Badge>
          <Badge variant="neutral" className="bg-surface font-mono tabular-nums">
            {usage.apps} / {draft.fleet.max_apps} apps
          </Badge>
        </div>
      }
    >
      <div className="grid grid-cols-1 gap-x-5 gap-y-4 sm:grid-cols-3">
        <NumberField
          id="settings-max-apps"
          label="Max apps"
          value={draft.fleet.max_apps}
          min={1}
          max={256}
          hint="Maximum components declared across local apps and projects (1–256)."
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
          hint="Total memory budget including per-kind overhead (64–1,048,576 MiB)."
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
          hint="Idle seconds before freezing web workloads (10–86,400 s)."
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
          hint="Polling cadence for connected repositories (60–3,600 s)."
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
          hint="Max duration for flake metadata and contract eval (10–3,600 s)."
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
          hint="Hard timeout per component build and Podman import (30–7,200 s)."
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
          hint="In-memory and on-disk ring buffer cap per build (4 KiB–16 MiB)."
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
          hint="Parallel derivations per nix build (1–16)."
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
          hint="CPU cores granted to each derivation (1–64)."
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
