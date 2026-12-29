import { Link } from "@tanstack/react-router";
import { ArrowLeft, Lock, Warning } from "@phosphor-icons/react";

import { ApiError } from "../api/client";
import { DeployWizardSkeleton } from "@/components/deploy-wizard/skeleton";
import { StepApps } from "@/components/deploy-wizard/step-apps";
import { StepName } from "@/components/deploy-wizard/step-name";
import { StepReview } from "@/components/deploy-wizard/step-review";
import { Stepper } from "@/components/deploy-wizard/stepper";
import { useDeployWizard } from "@/components/deploy-wizard/use-deploy-wizard";
import { EmptyState, PageActions, PageBreadcrumb, PageHead, PageStack, PageSub } from "@/components/page";
import { Button } from "@/components/ui/button";
import { blankForm } from "./member-form";

export function DeployWizardPage() {
  const wizard = useDeployWizard();
  const { session, form, create, importCompose, step, deployment } = wizard;

  if (session.isPending || (session.data?.can_operate && form.isPending)) {
    return (
      <PageStack>
        <PageHead>
          <div>
            <PageBreadcrumb items={[{ label: "Apps", to: "/apps" }, { label: "New deployment" }]} />
            <h1>New deployment</h1>
            <PageSub>Name a deployment, configure its apps, and launch them together.</PageSub>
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
        <DeployWizardSkeleton />
      </PageStack>
    );
  }

  if (wizard.readOnly) {
    return (
      <PageStack>
        <PageHead>
          <div>
            <PageBreadcrumb items={[{ label: "Apps", to: "/apps" }, { label: "New deployment" }]} />
            <h1>New deployment</h1>
            <PageSub>Operator or owner access is required to deploy applications.</PageSub>
          </div>
          <PageActions>
            <Button variant="default" size="sm" asChild>
              <Link to="/apps">
                <ArrowLeft aria-hidden="true" />
                Back to apps
              </Link>
            </Button>
          </PageActions>
        </PageHead>
        <div
          className="flex items-center gap-2.5 rounded-card border border-border bg-surface px-4 py-3 text-[13px] text-fg-2"
          role="status"
        >
          <Lock className="size-4 shrink-0 text-faint" aria-hidden="true" />
          <span>Read-only account. Operator or owner access required to deploy.</span>
        </div>
      </PageStack>
    );
  }

  if (form.isError || !form.data) {
    const message = form.error instanceof ApiError ? form.error.message : "Could not load the deploy form.";
    return (
      <EmptyState
        title={message}
        icon={<Warning aria-hidden="true" className="size-6" />}
        action={
          <Button asChild>
            <Link to="/apps">
              <ArrowLeft aria-hidden="true" />
              Back to apps
            </Link>
          </Button>
        }
      />
    );
  }

  const { kinds, max_members, existing_deployments } = form.data;

  return (
    <PageStack>
      <PageHead>
        <div>
          <PageBreadcrumb items={[{ label: "Apps", to: "/apps" }, { label: "New deployment" }]} />
          <h1>New deployment</h1>
          <PageSub>
            {step === 1 ? "Choose a deployment slug or add to an existing deployment." : null}
            {step === 2 ? `Configure apps for ${deployment}. Image tags resolve to sha256 automatically.` : null}
            {step === 3 ? `Review ${deployment} before deploying.` : null}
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

      <Stepper
        step={step}
        deployment={deployment}
        canGoStep2={wizard.nameValid}
        canGoStep3={wizard.canReview}
        onSelect={(next) => {
          if (next === 3) void wizard.tryReview();
          else wizard.setStep(next);
        }}
      />

      {step === 1 ? (
        <StepName
          deployment={deployment}
          nameValid={wizard.nameValid}
          existingDeployments={existing_deployments}
          onDeploymentChange={wizard.setDeployment}
          onContinue={() => wizard.setStep(2)}
        />
      ) : null}

      {step === 2 ? (
        <StepApps
          mode={wizard.step2Mode}
          deployment={deployment}
          rows={wizard.rows}
          active={wizard.active}
          dnsSuffix={form.data.dns_suffix ?? ""}
          maxMembers={max_members}
          profiles={wizard.profiles}
          kinds={kinds}
          usedPorts={wizard.allUsedPorts}
          fleetUsedPorts={wizard.usedPortsFromSpec}
          composeYaml={wizard.composeYaml}
          composeErrors={wizard.composeErrors}
          composeBusy={importCompose.isPending}
          importBanner={wizard.importBanner}
          linkCandidatesFor={wizard.linkCandidatesFor}
          errorsByIndex={wizard.errorsByIndex}
          memberProblems={wizard.memberProblems}
          filledCount={wizard.filled.length}
          onModeChange={(next) => void wizard.handleModeChange(next)}
          onComposeChange={(yaml) => {
            wizard.setComposeYaml(yaml);
            wizard.setComposeDirty(true);
            if (wizard.composeErrors.length > 0) wizard.setComposeErrors([]);
          }}
          onDismissBanner={() => wizard.setImportBanner(null)}
          onSelect={wizard.setActive}
          onRemove={wizard.removeMember}
          onAdd={() => {
            wizard.setMembers([...wizard.rows, blankForm(form.data.blank, wizard.allUsedPorts)]);
            wizard.setFormDirtySinceCompose(true);
            wizard.setActive(wizard.rows.length);
          }}
          onMemberChange={(index, patch) => {
            wizard.setClientFieldProblems({});
            wizard.setFormDirtySinceCompose(true);
            wizard.setMembers(wizard.rows.map((row, at) => (at === index ? { ...row, ...patch } : row)));
          }}
          onBack={() => wizard.setStep(1)}
          onReview={() => void wizard.tryReview()}
        />
      ) : null}

      {step === 3 ? (
        <StepReview
          deployment={deployment}
          dnsSuffix={form.data.dns_suffix ?? ""}
          filledCount={wizard.filled.length}
          entries={wizard.filledEntries}
          serverError={wizard.serverError}
          allProblems={wizard.allProblems}
          pending={wizard.resolving || create.isPending}
          pendingLabel={wizard.resolving ? "Resolving image digests…" : "Deploying…"}
          disabled={wizard.resolving || create.isPending || !wizard.canReview || wizard.readOnly}
          onEdit={(index) => {
            wizard.setActive(index);
            wizard.setStep(2);
          }}
          onBack={() => wizard.setStep(2)}
          onDeploy={() => void wizard.deploy()}
        />
      ) : null}
    </PageStack>
  );
}
