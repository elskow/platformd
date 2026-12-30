import { ArrowLeft, ArrowsClockwise, CheckCircle, CircleNotch, Cube, Eye, Stack, WarningCircle } from "@phosphor-icons/react";

import type { ProjectPreview } from "@/api/projects";
import { FieldError, Hint } from "@/components/field";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";

export function ContractStep({
  disabled,
  name,
  quotaMib,
  quotaApps,
  defaultQuotaMib = 256,
  defaultQuotaApps = 4,
  maxQuotaMib = 1024,
  maxQuotaApps = 12,
  onName,
  onQuotaMib,
  onQuotaApps,
  fieldErrors,
  nameProblem,
  pathProblem,
  canPreview,
  previewing,
  previewData,
  previewStale,
  previewFresh,
  creating,
  onBack,
  onPreview,
  onCreate,
}: {
  disabled: boolean;
  name: string;
  quotaMib: string;
  quotaApps: string;
  defaultQuotaMib?: number;
  defaultQuotaApps?: number;
  maxQuotaMib?: number;
  maxQuotaApps?: number;
  onName: (value: string) => void;
  onQuotaMib: (value: string) => void;
  onQuotaApps: (value: string) => void;
  fieldErrors: Record<string, string>;
  nameProblem: boolean;
  pathProblem: boolean;
  canPreview: boolean;
  previewing: boolean;
  previewData: ProjectPreview | undefined;
  previewStale: boolean;
  previewFresh: boolean;
  creating: boolean;
  onBack: () => void;
  onPreview: () => void;
  onCreate: () => void;
}) {
  const hasValidationIssue = Boolean(fieldErrors.name || fieldErrors.quota || nameProblem || pathProblem);

  const actionsDisabled = disabled || !canPreview || nameProblem || pathProblem || previewing || creating;

  return (
    <section className="overflow-hidden rounded-card border border-border bg-surface">
      {/* Header */}

      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2/50 px-4 py-3">
        <div className="flex min-w-0 items-center gap-2.5">
          <span className="grid size-6 shrink-0 place-items-center rounded-full bg-fg font-mono text-[11px] font-semibold text-bg">
            3
          </span>

          <div className="min-w-0">
            <h2 className="m-0 text-[14px] font-semibold leading-snug text-fg">Review deployment</h2>
            <p className="m-0 mt-0.5 text-[12px] leading-snug text-muted">Confirm the name and deployment limits.</p>
          </div>
        </div>

        {previewFresh ? (
          <span className="inline-flex h-5 items-center gap-1.5 rounded-full border border-green-border bg-green-soft px-2 text-[11px] font-medium text-fg">
            <CheckCircle aria-hidden="true" className="size-3" />
            Validated
          </span>
        ) : null}
      </div>

      {/* Form */}

      <div className="flex flex-col gap-4 p-4">
        <div className="grid grid-cols-1 gap-x-5 gap-y-4 sm:grid-cols-3">
          {/* Name */}

          <div className="flex min-w-0 flex-col gap-1.5">
            <div className="flex h-5 items-center justify-between gap-2">
              <Label htmlFor="project-name">Name</Label>
              <span className="font-mono text-[11px] text-muted">Required</span>
            </div>

            <Input
              id="project-name"
              value={name}
              disabled={disabled}
              onChange={(event) => onName(event.target.value)}
              placeholder="prospectus"
              autoComplete="off"
              spellCheck={false}
              aria-invalid={Boolean(fieldErrors.name)}
              className="h-9.5 bg-bg font-mono text-[13px] disabled:bg-surface-2/50 aria-[invalid=true]:border-red"
            />

            {fieldErrors.name ? (
              <FieldError>{fieldErrors.name}</FieldError>
            ) : (
              <Hint>3–32 lowercase letters, digits, and dashes.</Hint>
            )}
          </div>

          {/* Memory quota */}

          <div className="flex min-w-0 flex-col gap-1.5">
            <div className="flex h-5 items-center justify-between gap-2">
              <Label htmlFor="project-quota-mib">Quota MiB</Label>
              <span className="font-mono text-[11px] text-muted">32–{maxQuotaMib}</span>
            </div>

            <Input
              id="project-quota-mib"
              type="number"
              min={32}
              max={maxQuotaMib}
              value={quotaMib}
              disabled={disabled}
              placeholder={String(defaultQuotaMib)}
              onChange={(event) => onQuotaMib(event.target.value)}
              aria-invalid={Boolean(fieldErrors.quota)}
              className="h-9.5 bg-bg font-mono text-[13px] disabled:bg-surface-2/50 aria-[invalid=true]:border-red"
            />

            <Hint>Defaults to {defaultQuotaMib} MiB.</Hint>
          </div>

          {/* App quota */}

          <div className="flex min-w-0 flex-col gap-1.5">
            <div className="flex h-5 items-center justify-between gap-2">
              <Label htmlFor="project-quota-apps">Quota apps</Label>
              <span className="font-mono text-[11px] text-muted">1–{maxQuotaApps}</span>
            </div>

            <Input
              id="project-quota-apps"
              type="number"
              min={1}
              max={maxQuotaApps}
              value={quotaApps}
              disabled={disabled}
              placeholder={String(defaultQuotaApps)}
              onChange={(event) => onQuotaApps(event.target.value)}
              aria-invalid={Boolean(fieldErrors.quota)}
              className="h-9.5 bg-bg font-mono text-[13px] disabled:bg-surface-2/50 aria-[invalid=true]:border-red"
            />

            <Hint>Defaults to {defaultQuotaApps} apps.</Hint>
          </div>
        </div>

        {fieldErrors.quota ? <FieldError>{fieldErrors.quota}</FieldError> : null}

        {/* Contract preview */}

        {previewData ? (
          <div className="overflow-hidden rounded-card border border-border bg-surface">
            <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2/50 px-3.5 py-2">
              <div className="flex items-center gap-2">
                {previewData.errors.length > 0 ? (
                  <WarningCircle aria-hidden="true" className="size-3.5 text-red" />
                ) : (
                  <CheckCircle aria-hidden="true" className="size-3.5 text-green" />
                )}

                <span className="text-[12px] font-semibold text-fg">
                  {previewData.errors.length > 0 ? "Contract evaluation failed" : "Derived contract"}
                </span>

                <span className="rounded-control border border-border bg-surface px-1.5 py-0.5 font-mono text-[11px] text-fg-2">
                  {previewData.apps.length} {previewData.apps.length === 1 ? "app" : "apps"}
                </span>
              </div>

              {previewStale ? (
                <span className="inline-flex items-center gap-1 rounded-full border border-border bg-surface px-2 py-0.5 text-[11px] text-muted">
                  <ArrowsClockwise aria-hidden="true" className="size-2.5" />
                  Outdated
                </span>
              ) : null}
            </div>

            {previewData.apps.length > 0 ? (
              <ul className="m-0 list-none divide-y divide-border p-0">
                {previewData.apps.map((app) => (
                  <li
                    key={app.name}
                    className="flex min-w-0 flex-wrap items-center justify-between gap-x-3 gap-y-1 px-3.5 py-2.5"
                  >
                    <div className="flex min-w-0 items-center gap-2">
                      <Stack aria-hidden="true" className="size-3.5 shrink-0 text-muted" />

                      <span className="truncate font-mono text-[13px] font-medium text-fg">{app.name}</span>

                      <span className="shrink-0 rounded-control border border-border bg-surface-2 px-1.5 py-0.5 font-mono text-[11px] text-fg-2">
                        {app.kind}
                      </span>

                      {app.image === null ? (
                        <span className="shrink-0 rounded-control border border-blue-border bg-blue-soft px-1.5 py-0.5 font-mono text-[11px] text-blue">
                          nix build
                        </span>
                      ) : (
                        <span className="shrink-0 rounded-control border border-border bg-surface px-1.5 py-0.5 font-mono text-[11px] text-muted">
                          image
                        </span>
                      )}
                    </div>

                    <span className="rounded-control border border-border bg-surface-2/50 px-2 py-0.5 font-mono text-[12px] font-medium tabular-nums text-fg">
                      :{app.port}
                    </span>
                  </li>
                ))}
              </ul>
            ) : (
              <p className="m-0 px-3.5 py-3 text-[12px] text-muted">The contract derives no apps.</p>
            )}

            {previewData.errors.length > 0 ? (
              <ul className="m-0 flex list-none flex-col gap-1 border-t border-red-border bg-red-soft px-3.5 py-2.5 text-[12px] text-red">
                {previewData.errors.map((error) => (
                  <li key={error} className="flex items-start gap-2">
                    <WarningCircle aria-hidden="true" className="mt-0.5 size-3.5 shrink-0" />
                    <span>{error}</span>
                  </li>
                ))}
              </ul>
            ) : null}
          </div>
        ) : null}
      </div>

      {/* Footer */}

      <div className="flex flex-wrap items-center justify-between gap-3 border-t border-border bg-surface-2/30 px-4 py-3">
        <Button type="button" variant="ghost" size="sm" disabled={creating || previewing} onClick={onBack}>
          <ArrowLeft aria-hidden="true" />
          Back
        </Button>

        <div className="flex shrink-0 flex-wrap items-center gap-2">
          {hasValidationIssue && canPreview ? (
            <span className="hidden text-[11px] font-medium text-red sm:inline">Fix highlighted fields.</span>
          ) : null}

          <Button type="button" variant="default" size="sm" disabled={actionsDisabled} onClick={onPreview}>
            {previewing ? (
              <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
            ) : (
              <Eye aria-hidden="true" />
            )}

            {previewing ? "Evaluating…" : previewData ? "Re-evaluate" : "Preview"}
          </Button>

          <Button type="button" variant="primary" size="sm" disabled={actionsDisabled} onClick={onCreate}>
            {creating || previewing ? (
              <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
            ) : (
              <Cube aria-hidden="true" />
            )}

            {creating ? "Creating…" : previewing ? "Checking…" : "Create deployment"}
          </Button>
        </div>
      </div>
    </section>
  );
}
