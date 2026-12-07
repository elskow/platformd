import { Link } from "@tanstack/react-router";
import { ArrowLeft, Check, ChevronRight } from "lucide-react";

import { PageActions, PageHead, PageSub } from "@/components/page";
import { Button } from "@/components/ui/button";

const WIZARD_STEPS = [{ label: "Repository" }, { label: "Source" }, { label: "Review" }] as const;

export function slugFromRepo(fullName: string): string {
  const repoName = fullName.split("/")[1] ?? "";

  return repoName
    .toLowerCase()
    .replace(/[^a-z0-9-]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 32)
    .replace(/-+$/g, "");
}

export function WizardStepper({
  step,
  canGoStep2,
  canGoStep3,
  onSelect,
}: {
  step: 1 | 2 | 3;
  canGoStep2: boolean;
  canGoStep3: boolean;
  onSelect: (step: 1 | 2 | 3) => void;
}) {
  const completed = [step > 1 && canGoStep2, step > 2 && canGoStep3, false];

  return (
    <div className="flex flex-wrap items-center justify-between gap-3 border-b border-border pb-4">
      <nav aria-label="Deployment setup progress">
        <ol className="m-0 flex list-none items-center gap-2 p-0 sm:gap-3">
          {WIZARD_STEPS.map((item, index) => {
            const number = (index + 1) as 1 | 2 | 3;
            const active = step === number;
            const done = completed[index];

            const canNavigateBack = number < step && (number === 1 || (number === 2 && canGoStep2));

            return (
              <li key={item.label} className="flex items-center gap-2 sm:gap-3">
                <button
                  type="button"
                  disabled={!canNavigateBack && !active}
                  aria-current={active ? "step" : undefined}
                  onClick={() => {
                    if (canNavigateBack) onSelect(number);
                  }}
                  className={[
                    "inline-flex items-center gap-2 rounded-md text-[12px] transition-colors",
                    active
                      ? "font-semibold text-fg"
                      : done
                        ? "font-medium text-fg-2 hover:text-fg"
                        : "font-medium text-muted",
                    canNavigateBack ? "cursor-pointer" : "cursor-default",
                  ].join(" ")}
                >
                  <span
                    className={[
                      "grid size-5 shrink-0 place-items-center rounded-full border text-[10px] font-semibold",
                      active
                        ? "border-fg bg-fg text-bg"
                        : done
                          ? "border-green/40 bg-green-soft text-green"
                          : "border-border bg-surface text-muted",
                    ].join(" ")}
                  >
                    {done ? <Check aria-hidden="true" className="size-3" /> : number}
                  </span>

                  <span className="hidden sm:inline">{item.label}</span>
                  <span className="sm:hidden">{item.label}</span>
                </button>

                {index < WIZARD_STEPS.length - 1 ? (
                  <ChevronRight aria-hidden="true" className="size-3.5 shrink-0 text-faint" />
                ) : null}
              </li>
            );
          })}
        </ol>
      </nav>

      <span className="font-mono text-[11px] text-muted">Step {step} of 3</span>
    </div>
  );
}

export function WizardFooter({
  step,
  canContinue,
  onBack,
  onNext,
}: {
  step: 1 | 2 | 3;
  canContinue: boolean;
  onBack: () => void;
  onNext: () => void;
}) {
  if (step >= 3) return null;

  return (
    <div className="flex items-center justify-between gap-3 border-t border-border pt-4">
      <Button type="button" variant="ghost" size="sm" disabled={step === 1} onClick={onBack}>
        <ArrowLeft aria-hidden="true" />
        Back
      </Button>

      <div className="flex items-center gap-3">
        <span className="hidden font-mono text-[11px] text-muted sm:inline">Step {step} of 3</span>

        <Button type="button" variant="primary" size="sm" disabled={!canContinue} onClick={onNext}>
          Continue
          <ChevronRight aria-hidden="true" />
        </Button>
      </div>
    </div>
  );
}


export function ConnectRepoHeader() {
  return (
          <PageHead>
            <div className="min-w-0">
              <div className="mb-1 flex items-center gap-1.5 text-[12px] text-muted">
                <Link to="/apps" className="text-muted transition-colors hover:text-fg">
                  Apps
                </Link>

                <span className="text-faint">/</span>
                <span className="text-fg-2">Connect repo</span>
              </div>

              <h1>Connect repository</h1>

              <PageSub>
                Point platformd at a repository whose <code className="font-mono">flake.nix</code> exports the deployment
                contract.
              </PageSub>
            </div>

            <PageActions>
              <Button variant="default" size="sm" asChild>
                <Link to="/apps">
                  <ArrowLeft aria-hidden="true" />
                  Cancel
                </Link>
              </Button>
            </PageActions>
          </PageHead>
  );
}
