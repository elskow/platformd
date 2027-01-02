import { HardDrives, Warning } from "@phosphor-icons/react";

import type { FleetUsage } from "@/api/settings";
import {
  NumberField,
  SectionCard,
  ToggleRow,
  formatDuration,
  type SectionProps,
} from "./section-cards";

export function FleetSection({
  draft,
  errors,
  disabled,
  readOnly = false,
  pending = false,
  dirty,
  usage,
  update,
}: SectionProps & { usage: FleetUsage }) {
  const { enforce_limits: enforceLimits, scale_to_zero: scaleToZero } = draft.fleet;

  return (
    <SectionCard
      id="settings-fleet"
      dirty={dirty}
      icon={<HardDrives aria-hidden="true" className="size-4 text-muted" />}
      title="Fleet, Limits & Sleep"
      badge={
        <span className="font-mono text-[12px] tabular-nums text-faint">
          {enforceLimits
            ? `${usage.budget_mib_used} / ${draft.fleet.budget_mib} MiB · ${usage.apps} / ${draft.fleet.max_apps} apps`
            : `${usage.apps} apps · uncapped`}
        </span>
      }
    >
      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <ToggleRow
          id="settings-scale-to-zero"
          checked={scaleToZero}
          disabled={disabled}
          label="Scale to zero"
          hint="Freeze and stop idle web apps automatically to save RAM. Turn off to keep all web apps running."
          onChange={(checked) =>
            update((prev) => ({ ...prev, fleet: { ...prev.fleet, scale_to_zero: checked } }))
          }
        />
        <ToggleRow
          id="settings-enforce-limits"
          checked={enforceLimits}
          disabled={disabled}
          label="Enforce resource limits"
          hint="Apply fleet memory/app caps, project quotas, and per-container MemoryMax/CPUQuota."
          onChange={(checked) =>
            update((prev) => ({ ...prev, fleet: { ...prev.fleet, enforce_limits: checked } }))
          }
        />
      </div>

      {!enforceLimits ? (
        <div
          role="alert"
          className="flex items-start gap-2 rounded-control border border-amber-border bg-amber-soft px-3 py-2 text-[12px] leading-relaxed text-amber"
        >
          <Warning aria-hidden="true" className="mt-0.5 size-4 shrink-0" />
          <span>
            Resource limits are disabled. Fleet admission checks, LRU eviction, and container
            MemoryMax/CPUQuota caps are skipped. Stored cap values below are preserved if you turn
            limits back on.
          </span>
        </div>
      ) : null}

      <div className="grid grid-cols-1 gap-x-5 gap-y-4 sm:grid-cols-3">
        <NumberField
          id="settings-max-apps"
          label="Max apps"
          value={draft.fleet.max_apps}
          min={1}
          max={256}
          hint="Maximum components across local apps and projects."
          error={errors["fleet.max_apps"]}
          disabled={pending || !enforceLimits}
          readOnly={readOnly}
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
          disabled={pending || !enforceLimits}
          readOnly={readOnly}
          onChange={(value) => update((prev) => ({ ...prev, fleet: { ...prev.fleet, budget_mib: value } }))}
        />
        <NumberField
          id="settings-warm-after"
          label="Warm sleep delay (s)"
          value={draft.fleet.warm_after_secs}
          min={10}
          max={86_400}
          formatted={scaleToZero ? formatDuration(draft.fleet.warm_after_secs) : "off"}
          hint={
            scaleToZero
              ? "Idle seconds before freezing web workloads."
              : "Disabled while scale to zero is off."
          }
          error={errors["fleet.warm_after_secs"]}
          disabled={pending || !scaleToZero}
          readOnly={readOnly}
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
          disabled={pending || !enforceLimits}
          readOnly={readOnly}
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
          disabled={pending || !enforceLimits}
          readOnly={readOnly}
          onChange={(value) => update((prev) => ({ ...prev, fleet: { ...prev.fleet, default_quota_apps: value } }))}
        />
      </div>
    </SectionCard>
  );
}
