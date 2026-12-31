import { HardDrives } from "@phosphor-icons/react";

import type { AppForm } from "@/api/client";
import { ImageField } from "@/components/app-form/ImageField";
import { FieldError, Hint } from "@/components/field";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { MIN_MEM_MIB } from "@/lib/app-rules";
import { CPU_PRESETS, MEMORY_PRESETS } from "@/lib/app-yaml";

export function RuntimeCard({
  current,
  fieldErrors,
  dirty,
  patch,
  existingDeployments,
  parsedCurrentMem,
  enforceLimits = true,
}: {
  current: AppForm;
  fieldErrors: Record<string, string>;
  dirty: boolean;
  patch: (change: Partial<AppForm>) => void;
  existingDeployments: string[];
  parsedCurrentMem: number | null;
  enforceLimits?: boolean;
}) {
  return (
    <Card id="section-runtime" className="scroll-mt-6 overflow-hidden">
      <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-2 border-b border-border px-4 py-3">
        <div className="flex items-center gap-2">
          <HardDrives aria-hidden="true" className="size-4 text-muted" />
          <CardTitle className="text-[13px]">Image &amp; Runtime</CardTitle>
          {dirty ? (
            <span className="size-1.5 rounded-full bg-amber" aria-label="Edited" />
          ) : null}
        </div>
        <span className="font-mono text-[11.5px] text-faint">{current.kind}</span>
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
              <div className="flex flex-wrap items-center gap-x-2.5 gap-y-1 pt-0.5">
                <button
                  type="button"
                  onClick={() => patch({ deployment: "" })}
                  className={`cursor-pointer bg-transparent p-0 font-mono text-[11.5px] transition-colors ${
                    current.deployment === ""
                      ? "font-semibold text-fg underline underline-offset-4"
                      : "text-muted hover:text-fg"
                  }`}
                >
                  Ungrouped
                </button>
                {existingDeployments.map((dep) => (
                  <button
                    key={dep}
                    type="button"
                    onClick={() => patch({ deployment: dep })}
                    className={`cursor-pointer bg-transparent p-0 font-mono text-[11.5px] transition-colors ${
                      current.deployment === dep
                        ? "font-semibold text-fg underline underline-offset-4"
                        : "text-muted hover:text-fg"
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

        {current.kind !== "job" ? (
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="edit-port">Container port</Label>
            <Input
              id="edit-port"
              value={current.port}
              inputMode="numeric"
              placeholder={current.kind === "web" ? "8080 (default)" : "5432"}
              aria-invalid={fieldErrors.port ? true : undefined}
              onChange={(event) => patch({ port: event.target.value })}
              className="h-8 bg-bg font-mono text-[13px] tabular-nums aria-[invalid=true]:border-red"
            />
            <Hint>
              {current.kind === "web"
                ? "Leave blank if your app listens on $PORT (8080)."
                : "Internal port on the shared network (e.g. 5432)."}
            </Hint>
            {fieldErrors.port ? <FieldError>{fieldErrors.port}</FieldError> : null}
          </div>
        ) : null}

        {!enforceLimits ? (
          <div className="rounded-control border border-border bg-surface-2/40 px-3 py-2 text-[12px] text-muted md:col-span-2">
            Resource limits are currently turned off globally in Settings. Memory and CPU values
            below are saved for later, but this container runs uncapped.
          </div>
        ) : null}

        <div className="flex flex-col gap-1.5">
          <div className="flex items-center justify-between gap-2">
            <Label htmlFor="edit-mem">Memory limit</Label>
            <span className="font-mono text-[11px] text-muted">Min {MIN_MEM_MIB}MiB</span>
          </div>
          <Input
            id="edit-mem"
            value={current.mem}
            spellCheck={false}
            aria-invalid={fieldErrors.mem ? true : undefined}
            onChange={(event) => patch({ mem: event.target.value })}
            className="h-8 bg-bg font-mono text-[13px] aria-[invalid=true]:border-red"
          />
          <div className="flex flex-wrap items-center gap-x-2.5 gap-y-1 pt-0.5">
            {MEMORY_PRESETS.map((preset) => {
              const isActive = parsedCurrentMem === preset.mib;
              return (
                <button
                  key={preset.label}
                  type="button"
                  onClick={() => patch({ mem: preset.label })}
                  className={`cursor-pointer bg-transparent p-0 font-mono text-[11.5px] transition-colors ${
                    isActive
                      ? "font-semibold text-fg underline underline-offset-4"
                      : "text-muted hover:text-fg"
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
          <div className="flex flex-wrap items-center gap-x-2.5 gap-y-1 pt-0.5">
            {CPU_PRESETS.map((preset) => {
              const isActive = Number.parseFloat(current.cpu) === Number.parseFloat(preset);
              return (
                <button
                  key={preset}
                  type="button"
                  onClick={() => patch({ cpu: preset })}
                  className={`cursor-pointer bg-transparent p-0 font-mono text-[11.5px] transition-colors ${
                    isActive
                      ? "font-semibold text-fg underline underline-offset-4"
                      : "text-muted hover:text-fg"
                  }`}
                >
                  {preset}
                </button>
              );
            })}
          </div>
          {fieldErrors.cpu ? <FieldError>{fieldErrors.cpu}</FieldError> : null}
        </div>

        <div className="flex flex-col gap-1.5 md:col-span-2">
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
