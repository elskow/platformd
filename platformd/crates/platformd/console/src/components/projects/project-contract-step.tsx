import { FolderGit2, LoaderCircle, Rocket } from "lucide-react";

import type { ProjectPreview } from "@/api/projects";
import { FieldError } from "@/components/field";
import { Step } from "@/components/projects/project-source-steps";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";

export function ContractStep({
  disabled,
  name,
  quotaMib,
  quotaApps,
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
  onPreview,
  onCreate,
}: {
  disabled: boolean;
  name: string;
  quotaMib: string;
  quotaApps: string;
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
  onPreview: () => void;
  onCreate: () => void;
}) {
  return (
    <Step
      index={4}
      title="Name, quota, and preview"
      description="Preview derives the app names and ports from the contract before anything is written."
      disabled={disabled}
    >
      <div className="grid gap-3 sm:grid-cols-3">
        <div className="flex min-w-0 flex-col gap-1">
          <Label htmlFor="project-name">Name</Label>
          <Input
            id="project-name"
            value={name}
            onChange={(event) => onName(event.target.value)}
            placeholder="prospectus"
            autoComplete="off"
            spellCheck={false}
            aria-invalid={Boolean(fieldErrors.name)}
            className="h-8 bg-bg font-mono"
          />
          {fieldErrors.name ? <FieldError>{fieldErrors.name}</FieldError> : null}
        </div>

        <div className="flex min-w-0 flex-col gap-1">
          <Label htmlFor="project-quota-mib">Quota MiB</Label>
          <Input
            id="project-quota-mib"
            type="number"
            min={32}
            max={1024}
            value={quotaMib}
            placeholder="256"
            onChange={(event) => onQuotaMib(event.target.value)}
            aria-invalid={Boolean(fieldErrors.quota)}
            className="h-8 bg-bg font-mono"
          />
        </div>

        <div className="flex min-w-0 flex-col gap-1">
          <Label htmlFor="project-quota-apps">Quota apps</Label>
          <Input
            id="project-quota-apps"
            type="number"
            min={1}
            max={12}
            value={quotaApps}
            placeholder="4"
            onChange={(event) => onQuotaApps(event.target.value)}
            aria-invalid={Boolean(fieldErrors.quota)}
            className="h-8 bg-bg font-mono"
          />
        </div>
      </div>

      {fieldErrors.quota ? <FieldError className="mt-2">{fieldErrors.quota}</FieldError> : null}

      <div className="mt-3 flex flex-wrap items-center gap-2">
        <Button
          type="button"
          size="sm"
          disabled={!canPreview || nameProblem || pathProblem || previewing}
          onClick={onPreview}
        >
          {previewing ? (
            <LoaderCircle aria-hidden="true" className="motion-safe:animate-spin" />
          ) : (
            <FolderGit2 aria-hidden="true" />
          )}
          {previewing ? "Evaluating…" : "Preview"}
        </Button>
        <span className="text-[11.5px] text-muted">Nothing is written until you create the project.</span>
      </div>

      {previewData ? (
        <div className="mt-3 rounded-control border border-border bg-bg">
          {previewData.apps.length > 0 ? (
            <ul className="m-0 list-none divide-y divide-border p-0">
              {previewData.apps.map((app) => (
                <li
                  key={app.name}
                  className="flex min-w-0 flex-wrap items-center justify-between gap-x-3 gap-y-1 px-3 py-2"
                >
                  <div className="flex min-w-0 items-center gap-2">
                    <span className="truncate font-mono text-[12px] text-fg">{app.name}</span>
                    <span className="shrink-0 rounded-control border border-border bg-surface-2/60 px-1.5 py-px font-mono text-[10.5px] text-muted">
                      {app.kind}
                    </span>
                  </div>
                  <span className="font-mono text-[11.5px] tabular-nums text-muted">:{app.port}</span>
                </li>
              ))}
            </ul>
          ) : (
            <p className="m-0 px-3 py-2 text-[12px] text-muted">The contract derives no apps.</p>
          )}

          {previewData.errors.length > 0 ? (
            <ul className="m-0 list-none border-t border-border px-3 py-2 text-[12px] text-red">
              {previewData.errors.map((error) => (
                <li key={error}>{error}</li>
              ))}
            </ul>
          ) : null}
        </div>
      ) : null}

      {previewStale ? (
        <p className="m-0 mt-2 text-[11.5px] text-amber">Inputs changed — creating will re-evaluate the contract automatically.</p>
      ) : null}

      <div className="mt-3 flex flex-wrap items-center gap-2">
        <Button
          type="button"
          variant="primary"
          size="sm"
          disabled={!canPreview || nameProblem || pathProblem || previewing || creating}
          onClick={onCreate}
        >
          {creating || (previewing && !previewFresh) ? (
            <LoaderCircle aria-hidden="true" className="motion-safe:animate-spin" />
          ) : (
            <Rocket aria-hidden="true" />
          )}
          {creating ? "Creating…" : "Create deployment"}
        </Button>
        {fieldErrors.name && canPreview ? (
          <span className="text-[11.5px] text-red">Fix the highlighted fields before creating.</span>
        ) : null}
      </div>
    </Step>
  );
}
