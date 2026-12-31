import { useMemo, useState } from "react";
import { Check, CircleNotch, SlidersHorizontal } from "@phosphor-icons/react";

import { ApiError, type AppRow, type ComponentOverrides, type ProjectSummary } from "@/api/client";
import { useUpdateProject } from "@/api/project-hooks";
import { FieldError } from "@/components/field";
import {
  AlertDialog,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { useToast } from "@/components/ui/toast";
import { MIN_MEM_MIB, parseMemMib } from "@/lib/app-rules";
import { CPU_PRESETS, MEMORY_PRESETS } from "@/lib/app-yaml";

function componentKey(projectName: string, appName: string): string {
  const prefix = `${projectName}-`;
  return appName.startsWith(prefix) ? appName.slice(prefix.length) : appName;
}

export function ProjectLimitsDialog({
  name,
  project,
  members,
  enforceLimits = true,
  onClose,
}: {
  name: string;
  project: ProjectSummary;
  members: AppRow[];
  enforceLimits?: boolean;
  onClose: () => void;
}) {
  const update = useUpdateProject(name);
  const toast = useToast();

  const keys = useMemo(() => {
    const fromMembers = members.map((m) => componentKey(name, m.name));
    const fromOverrides = Object.keys(project.components ?? {});
    return Array.from(new Set([...fromMembers, ...fromOverrides])).sort();
  }, [members, name, project.components]);

  const initialRows = useMemo(() => {
    const next: Record<string, { mem: string; cpu: string; always_on: boolean }> = {};
    for (const key of keys) {
      const ov = project.components?.[key];
      const member = members.find((m) => componentKey(name, m.name) === key);
      next[key] = {
        mem: ov?.mem ?? (member?.mem_limit_mib ? `${member.mem_limit_mib}MiB` : "128MiB"),
        cpu: ov?.cpu != null ? String(ov.cpu) : "0.25",
        always_on: ov?.always_on ?? Boolean(member?.always_on),
      };
    }
    return next;
  }, [keys, members, name, project.components]);

  const [rows, setRows] = useState<Record<string, { mem: string; cpu: string; always_on: boolean }>>(initialRows);
  const [error, setError] = useState<string | null>(null);
  const busy = update.isPending;

  const totalMib = keys.reduce((sum, key) => {
    const mib = parseMemMib(rows[key]?.mem ?? "128MiB");
    return sum + (mib ?? 0);
  }, 0);
  const overQuota = enforceLimits && totalMib > project.quota_mib;

  const patchRow = (key: string, patch: Partial<{ mem: string; cpu: string; always_on: boolean }>) => {
    setError(null);
    setRows((prev) => ({
      ...prev,
      [key]: { ...(prev[key] ?? { mem: "128MiB", cpu: "0.25", always_on: false }), ...patch },
    }));
  };

  const handleSave = () => {
    const components: Record<string, ComponentOverrides> = {};
    for (const key of keys) {
      const row = rows[key] ?? { mem: "128MiB", cpu: "0.25", always_on: false };
      const mib = parseMemMib(row.mem);
      if (mib === null || mib < MIN_MEM_MIB) {
        setError(`${key}: memory must be at least ${MIN_MEM_MIB}MiB (e.g. 128MiB, 512MiB).`);
        return;
      }
      const cpu = Number(row.cpu.trim());
      if (!Number.isFinite(cpu) || cpu <= 0 || cpu > 4) {
        setError(`${key}: CPU must be > 0 and <= 4.`);
        return;
      }
      const member = members.find((m) => componentKey(name, m.name) === key);
      const isWeb = !member || member.kind === "web";
      const prevAlwaysOn = project.components?.[key]?.always_on;
      const entry: ComponentOverrides = { mem: `${mib}MiB`, cpu };
      if (isWeb && (row.always_on || prevAlwaysOn !== undefined)) {
        entry.always_on = row.always_on;
      }
      components[key] = entry;
    }
    setError(null);
    update.mutate(
      { components },
      {
        onSuccess: () => {
          toast.success(`Updated resource limits for ${name}.`);
          onClose();
        },
        onError: (reason) => {
          setError(reason instanceof ApiError ? reason.message : "Could not update limits.");
        },
      },
    );
  };

  return (
    <AlertDialog
      open
      onOpenChange={(open) => {
        if (!open && !busy) onClose();
      }}
    >
      <AlertDialogContent className="max-w-xl">
        <AlertDialogHeader>
          <AlertDialogTitle className="flex items-center gap-2">
            <SlidersHorizontal aria-hidden="true" className="size-4 text-muted" />
            <span>Limits for {name}</span>
          </AlertDialogTitle>
          <AlertDialogDescription>
            Limits live on this server — your flake.nix stays portable. Changes apply without rebuilding the Nix image.
          </AlertDialogDescription>
        </AlertDialogHeader>

        {keys.length === 0 ? (
          <p className="m-0 rounded-control border border-border bg-surface-2/40 px-3 py-3 text-[12px] text-muted">
            Sync this project first so its components appear here.
          </p>
        ) : (
          <div className="flex flex-col gap-3 py-1">
            {keys.map((key) => {
              const row = rows[key] ?? { mem: "128MiB", cpu: "0.25", always_on: false };
              const parsedMem = parseMemMib(row.mem);
              const member = members.find((m) => componentKey(name, m.name) === key);
              const isWeb = !member || member.kind === "web";
              return (
                <div
                  key={key}
                  className="rounded-control border border-border bg-surface-2/30 p-3"
                >
                  <div className="mb-2 flex items-center justify-between gap-2">
                    <span className="font-mono text-[13px] font-medium text-fg">{key}</span>
                    {isWeb ? (
                      <label className="inline-flex cursor-pointer items-center gap-1.5 text-[12px] text-fg-2">
                        <Checkbox
                          checked={row.always_on}
                          disabled={busy}
                          onCheckedChange={(checked) => patchRow(key, { always_on: checked === true })}
                        />
                        <span>Always on</span>
                      </label>
                    ) : (
                      <span className="font-mono text-[11px] text-faint">min {MIN_MEM_MIB} MiB</span>
                    )}
                  </div>
                  <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                    <div className="flex flex-col gap-1.5">
                      <Label htmlFor={`limit-${key}-mem`} className="text-[11px] text-muted">
                        Memory
                      </Label>
                      <Input
                        id={`limit-${key}-mem`}
                        value={row.mem}
                        disabled={busy}
                        onChange={(event) => patchRow(key, { mem: event.target.value })}
                        className="h-8 bg-bg font-mono text-[12px]"
                      />
                      <div className="flex flex-wrap gap-1">
                        {MEMORY_PRESETS.map((preset) => (
                          <Button
                            key={preset.label}
                            type="button"
                            size="xs"
                            variant={parsedMem === preset.mib ? "default" : "ghost"}
                            disabled={busy}
                            onClick={() => patchRow(key, { mem: preset.label })}
                            className={`font-mono ${parsedMem === preset.mib ? "border-fg-2/40 bg-surface-2 text-fg" : "border-border text-muted"}`}
                          >
                            {preset.label}
                          </Button>
                        ))}
                      </div>
                    </div>
                    <div className="flex flex-col gap-1.5">
                      <Label htmlFor={`limit-${key}-cpu`} className="text-[11px] text-muted">
                        CPU cores
                      </Label>
                      <Input
                        id={`limit-${key}-cpu`}
                        value={row.cpu}
                        disabled={busy}
                        onChange={(event) => patchRow(key, { cpu: event.target.value })}
                        className="h-8 bg-bg font-mono text-[12px]"
                      />
                      <div className="flex flex-wrap gap-1">
                        {CPU_PRESETS.map((preset) => (
                          <Button
                            key={preset}
                            type="button"
                            size="xs"
                            variant={Number.parseFloat(row.cpu) === Number.parseFloat(preset) ? "default" : "ghost"}
                            disabled={busy}
                            onClick={() => patchRow(key, { cpu: preset })}
                            className={`font-mono ${
                              Number.parseFloat(row.cpu) === Number.parseFloat(preset)
                                ? "border-fg-2/40 bg-surface-2 text-fg"
                                : "border-border text-muted"
                            }`}
                          >
                            {preset}
                          </Button>
                        ))}
                      </div>
                    </div>
                  </div>
                </div>
              );
            })}

            <div
              className={`flex items-center justify-between rounded-control border px-3 py-2 font-mono text-[12px] tabular-nums ${
                overQuota
                  ? "border-red-border bg-red-soft text-red"
                  : "border-border bg-surface-2/40 text-fg-2"
              }`}
            >
              <span>Total component memory</span>
              <span>
                {enforceLimits ? `${totalMib} / ${project.quota_mib} MiB` : `${totalMib} MiB · Fleet quotas disabled`}
              </span>
            </div>
          </div>
        )}

        {error ? <FieldError>{error}</FieldError> : null}

        <AlertDialogFooter>
          <AlertDialogCancel disabled={busy}>Cancel</AlertDialogCancel>
          <Button
            type="button"
            variant="primary"
            disabled={busy || keys.length === 0 || overQuota}
            onClick={handleSave}
          >
            {busy ? (
              <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
            ) : (
              <Check aria-hidden="true" />
            )}
            {busy ? "Saving…" : "Save limits"}
          </Button>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
