import { HardDrives, Lock } from "@phosphor-icons/react";

import type { AppForm } from "@/api/client";
import { ImageField } from "@/components/app-form/ImageField";
import { FieldError, Hint } from "@/components/field";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { CPU_PRESETS, MEMORY_PRESETS } from "@/lib/app-yaml";

export type RuntimeProfile = { name: string; label: string; floor_mib: number };

export function RuntimeCard({
  current,
  fieldErrors,
  profiles,
  floor,
  dirty,
  patch,
  onProfileChange,
  existingDeployments,
  parsedCurrentMem,
}: {
  current: AppForm;
  fieldErrors: Record<string, string>;
  profiles: RuntimeProfile[];
  floor: number | undefined;
  dirty: boolean;
  patch: (change: Partial<AppForm>) => void;
  onProfileChange: (profile: string) => void;
  existingDeployments: string[];
  parsedCurrentMem: number | null;
}) {
  return (
    <Card id="section-runtime" className="scroll-mt-6 overflow-hidden">
      <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-2 border-b border-border px-4 py-3">
        <div className="flex items-center gap-2">
          <HardDrives aria-hidden="true" className="size-4 text-muted" />
          <CardTitle className="text-[13px]">Image &amp; Runtime</CardTitle>
          {dirty ? (
            <span className="inline-flex h-4.5 items-center rounded-full border border-amber-border bg-amber-soft px-1.5 text-[11px] font-medium text-amber">
              Edited
            </span>
          ) : null}
        </div>
        <span
          title="Port is fixed at creation. Delete and recreate the app to assign a different port."
          className="inline-flex h-6 items-center gap-1.5 rounded-control border border-border bg-surface-2/50 px-2 font-mono text-[12px] text-muted"
        >
          <Lock aria-hidden="true" className="size-3 text-faint" />
          <span>Port :{current.port}</span>
        </span>
      </CardHeader>

      <CardContent className="grid grid-cols-1 gap-x-5 gap-y-4 p-4 md:grid-cols-2">
        <div className="md:col-span-2">
          <ImageField
            id="edit-image"
            value={current.image}
            error={fieldErrors.image}
            onChange={(image) => patch({ image })}
          />
        </div>

        <div className="flex flex-col gap-1.5">
          <Label htmlFor="edit-deployment">Deployment group</Label>
          <Input
            id="edit-deployment"
            list="edit-deployment-names"
            value={current.deployment}
            placeholder="Ungrouped"
            spellCheck={false}
            autoComplete="off"
            aria-invalid={fieldErrors.deployment ? true : undefined}
            onChange={(event) => patch({ deployment: event.target.value.trim().toLowerCase() })}
            className="h-8 bg-bg font-mono text-[13px]"
          />
          {existingDeployments.length > 0 ? (
            <>
              <datalist id="edit-deployment-names">
                {existingDeployments.map((dep) => (
                  <option key={dep} value={dep} />
                ))}
              </datalist>
              <div className="flex flex-wrap items-center gap-1 pt-0.5">
                <button
                  type="button"
                  onClick={() => patch({ deployment: "" })}
                  className={`inline-flex h-5 items-center rounded-control border px-1.5 font-mono text-[11px] transition-colors ${
                    current.deployment === ""
                      ? "border-fg-2/40 bg-surface-2 text-fg"
                      : "border-border bg-surface text-muted hover:border-fg-2/25 hover:text-fg"
                  }`}
                >
                  Ungrouped
                </button>
                {existingDeployments.map((dep) => (
                  <button
                    key={dep}
                    type="button"
                    onClick={() => patch({ deployment: dep })}
                    className={`inline-flex h-5 items-center rounded-control border px-1.5 font-mono text-[11px] transition-colors ${
                      current.deployment === dep
                        ? "border-fg-2/40 bg-surface-2 text-fg"
                        : "border-border bg-surface text-muted hover:border-fg-2/25 hover:text-fg"
                    }`}
                  >
                    {dep}
                  </button>
                ))}
              </div>
            </>
          ) : null}
          {fieldErrors.deployment ? <FieldError>{fieldErrors.deployment}</FieldError> : null}
        </div>

        <div className="flex flex-col gap-1.5">
          <Label htmlFor="edit-profile">Runtime profile</Label>
          <Select value={current.profile} onValueChange={onProfileChange}>
            <SelectTrigger id="edit-profile" className="h-8 w-full bg-bg text-[13px]">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {profiles.map((profile) => (
                <SelectItem key={profile.name} value={profile.name}>
                  {profile.label} ({profile.floor_mib} MiB min)
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          <Hint>Sets baseline health defaults and minimum memory floor.</Hint>
        </div>

        <div className="flex flex-col gap-1.5">
          <div className="flex items-center justify-between gap-2">
            <Label htmlFor="edit-mem">Memory limit</Label>
            {floor ? <span className="font-mono text-[11px] text-muted">Min {floor}MiB</span> : null}
          </div>
          <Input
            id="edit-mem"
            value={current.mem}
            spellCheck={false}
            aria-invalid={fieldErrors.mem ? true : undefined}
            onChange={(event) => patch({ mem: event.target.value })}
            className="h-8 bg-bg font-mono text-[13px] aria-[invalid=true]:border-red"
          />
          <div className="flex flex-wrap items-center gap-1 pt-0.5">
            {MEMORY_PRESETS.map((preset) => {
              const belowFloor = typeof floor === "number" && preset.mib < floor;
              const isActive = parsedCurrentMem === preset.mib;
              return (
                <button
                  key={preset.label}
                  type="button"
                  disabled={belowFloor}
                  onClick={() => patch({ mem: preset.label })}
                  title={belowFloor ? `Below ${current.profile} profile floor (${floor}MiB)` : undefined}
                  className={`inline-flex h-5 items-center rounded-control border px-1.5 font-mono text-[11px] transition-colors disabled:cursor-not-allowed disabled:opacity-40 ${
                    isActive
                      ? "border-fg-2/40 bg-surface-2 text-fg"
                      : "border-border bg-surface text-muted hover:border-fg-2/25 hover:text-fg"
                  }`}
                >
                  {preset.label}
                </button>
              );
            })}
          </div>
          {fieldErrors.mem ? <FieldError>{fieldErrors.mem}</FieldError> : null}
        </div>

        <div className="flex flex-col gap-1.5">
          <div className="flex items-center justify-between gap-2">
            <Label htmlFor="edit-cpu">CPU cores</Label>
            <span className="font-mono text-[11px] text-muted">0.1 – 4.0</span>
          </div>
          <Input
            id="edit-cpu"
            value={current.cpu}
            spellCheck={false}
            aria-invalid={fieldErrors.cpu ? true : undefined}
            onChange={(event) => patch({ cpu: event.target.value })}
            className="h-8 bg-bg font-mono text-[13px] aria-[invalid=true]:border-red"
          />
          <div className="flex flex-wrap items-center gap-1 pt-0.5">
            {CPU_PRESETS.map((preset) => {
              const isActive = Number.parseFloat(current.cpu) === Number.parseFloat(preset);
              return (
                <button
                  key={preset}
                  type="button"
                  onClick={() => patch({ cpu: preset })}
                  className={`inline-flex h-5 items-center rounded-control border px-1.5 font-mono text-[11px] transition-colors ${
                    isActive
                      ? "border-fg-2/40 bg-surface-2 text-fg"
                      : "border-border bg-surface text-muted hover:border-fg-2/25 hover:text-fg"
                  }`}
                >
                  {preset}
                </button>
              );
            })}
          </div>
          {fieldErrors.cpu ? <FieldError>{fieldErrors.cpu}</FieldError> : null}
        </div>

        {current.kind === "web" ? (
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="edit-target-port">Container port</Label>
            <Input
              id="edit-target-port"
              value={current.target_port ?? ""}
              inputMode="numeric"
              placeholder="Same as managed + 1000"
              aria-invalid={fieldErrors.target_port ? true : undefined}
              onChange={(event) => patch({ target_port: event.target.value })}
              className="h-8 bg-bg font-mono text-[13px] tabular-nums aria-[invalid=true]:border-red"
            />
            <Hint>Set if the image listens on a fixed port like 80 or 3000.</Hint>
            {fieldErrors.target_port ? <FieldError>{fieldErrors.target_port}</FieldError> : null}
          </div>
        ) : null}

        <div className={`flex flex-col gap-1.5 ${current.kind === "web" ? "" : "md:col-span-2"}`}>
          <Label htmlFor="edit-command">Command override</Label>
          <Input
            id="edit-command"
            value={current.command ?? ""}
            spellCheck={false}
            autoComplete="off"
            placeholder="Image default entrypoint"
            aria-invalid={fieldErrors.command ? true : undefined}
            onChange={(event) => patch({ command: event.target.value })}
            className="h-8 bg-bg font-mono text-[13px] aria-[invalid=true]:border-red"
          />
          <Hint>Optional command passed to Podman (e.g. redis-server --appendonly yes).</Hint>
          {fieldErrors.command ? <FieldError>{fieldErrors.command}</FieldError> : null}
        </div>
      </CardContent>
    </Card>
  );
}
