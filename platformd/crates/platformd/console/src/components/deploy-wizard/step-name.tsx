import { ArrowRight, Stack, WarningCircle } from "@phosphor-icons/react";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";

export function StepName({
  deployment,
  nameValid,
  existingDeployments,
  onDeploymentChange,
  onContinue,
}: {
  deployment: string;
  nameValid: boolean;
  existingDeployments: string[];
  onDeploymentChange: (value: string) => void;
  onContinue: () => void;
}) {
  return (
    <form
      className="overflow-hidden rounded-card border border-border bg-surface"
      onSubmit={(event) => {
        event.preventDefault();
        if (nameValid) onContinue();
      }}
    >
      <div className="flex items-center justify-between gap-2 border-b border-border bg-surface-2/40 px-4 py-2.5">
        <div className="flex items-center gap-2">
          <Stack className="size-3.5 text-faint" aria-hidden="true" />
          <h2 className="m-0 text-[13px] font-medium tracking-[-0.01em] text-fg">Deployment</h2>
          <span className="inline-flex h-5 items-center rounded-full border border-border bg-bg px-2 font-mono text-[11px] text-muted">
            slug
          </span>
        </div>
        <span className="font-mono text-[11.5px] text-faint">3–32 chars · a–z, 0–9, -</span>
      </div>

      <div className="grid grid-cols-[minmax(0,1fr)_minmax(0,1.5fr)] items-start gap-x-6 gap-y-2 p-4 [@media(max-width:820px)]:grid-cols-1">
        <div className="flex flex-col gap-0.5 pt-1 [@media(max-width:820px)]:pt-0">
          <Label htmlFor="deployment-name" className="text-[12.5px] font-medium text-fg">
            Deployment name
          </Label>
          <span className="text-[12px] text-muted">
            Shared group for apps that start, stop, and link together.
          </span>
        </div>

        <div className="flex flex-col gap-2">
          <Input
            id="deployment-name"
            value={deployment}
            autoComplete="off"
            autoFocus
            placeholder="storefront"
            aria-invalid={deployment.length > 0 && !nameValid ? true : undefined}
            onChange={(event) => onDeploymentChange(event.target.value.trim().toLowerCase())}
            className="h-8 bg-bg font-mono text-[12.5px] aria-[invalid=true]:border-red"
          />
          {existingDeployments.length > 0 ? (
            <div className="flex flex-wrap items-center gap-1.5">
              <span className="text-[12px] text-muted">Existing:</span>
              {existingDeployments.map((name) => (
                <button
                  key={name}
                  type="button"
                  onClick={() => onDeploymentChange(name)}
                  className={`cursor-pointer rounded-control border px-2 py-0.5 font-mono text-[11.5px] transition-colors duration-120 ease-quiet ${
                    deployment === name
                      ? "border-accent bg-accent text-accent-fg"
                      : "border-border bg-bg text-muted hover:border-border-strong hover:text-fg"
                  }`}
                >
                  {name}
                </button>
              ))}
            </div>
          ) : null}
          {deployment && !nameValid ? (
            <p className="m-0 flex items-center gap-1.5 text-[12px] text-red" role="alert">
              <WarningCircle className="size-3.5 shrink-0" aria-hidden="true" />
              <span>Use 3–32 lowercase letters, numbers, or hyphens; start with a letter and end with a letter or number.</span>
            </p>
          ) : null}
        </div>
      </div>

      <div className="flex items-center justify-between gap-3 border-t border-border bg-surface-2/30 px-4 py-2.5">
        <span className="font-mono text-[11.5px] text-faint">
          {nameValid ? `deploy/${deployment}` : "3–32 chars"}
        </span>
        <Button type="submit" variant="primary" size="sm" className="h-8 gap-1.5" disabled={!nameValid}>
          Continue
          <ArrowRight aria-hidden="true" className="size-3.5" />
        </Button>
      </div>
    </form>
  );
}
