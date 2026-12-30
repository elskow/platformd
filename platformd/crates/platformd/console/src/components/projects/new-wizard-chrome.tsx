import { Link } from "@tanstack/react-router";
import { ArrowLeft, CaretRight } from "@phosphor-icons/react";

import { PageActions, PageBreadcrumb, PageHead, PageSub } from "@/components/page";
import { Button } from "@/components/ui/button";
import { WizardStepperBar, type StepperItem } from "@/components/ui/wizard-stepper";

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
  const items: StepperItem<1 | 2 | 3>[] = [
    { id: 1, label: "Repository", subtitle: "GitHub source", completed: step > 1 && canGoStep2, unlocked: true },
    { id: 2, label: "Source", subtitle: "Branch & path", completed: step > 2 && canGoStep3, unlocked: canGoStep2 && step >= 2 },
    { id: 3, label: "Review", subtitle: "Contract & quotas", completed: false, unlocked: canGoStep3 && step >= 3 },
  ];

  return <WizardStepperBar ariaLabel="Deployment setup progress" steps={items} current={step} onSelect={onSelect} />;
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
          <CaretRight aria-hidden="true" className="size-3" weight="bold" />
        </Button>
      </div>
    </div>
  );
}

export function ConnectRepoHeader() {
  return (
    <PageHead>
      <div className="min-w-0">
        <PageBreadcrumb
          items={[
            { label: "Apps", to: "/apps" },
            { label: "Connect repo" },
          ]}
        />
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
