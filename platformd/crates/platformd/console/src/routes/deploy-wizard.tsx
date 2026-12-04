import { Link, useNavigate } from "@tanstack/react-router";
import { useState } from "react";
import { ArrowLeft, Lock, TriangleAlert, X } from "lucide-react";

import { useDeployForm, useCreateDeployment, useSession } from "../api/hooks";
import { ApiError } from "../api/client";
import { DeployWizardSkeleton } from "@/components/deploy-wizard/skeleton";
import { StepApps } from "@/components/deploy-wizard/step-apps";
import { StepName } from "@/components/deploy-wizard/step-name";
import { StepReview } from "@/components/deploy-wizard/step-review";
import { Stepper } from "@/components/deploy-wizard/stepper";
import { EmptyState, PageActions, PageHead, PageSub } from "@/components/page";
import { Button } from "@/components/ui/button";
import { blankForm, type MemberForm } from "./member-form";

const NAME_RE = /^[a-z][a-z0-9-]{2,31}[a-z0-9]$/;

export function DeployWizardPage() {
  const session = useSession();
  const form = useDeployForm();
  const create = useCreateDeployment();
  const navigate = useNavigate();
  const [deployment, setDeployment] = useState("");
  const [members, setMembers] = useState<MemberForm[] | null>(null);
  const [active, setActive] = useState(0);
  const [step, setStep] = useState<1 | 2 | 3>(1);

  const serverError = create.error instanceof ApiError ? create.error : null;
  const readOnly = Boolean(session.data && !session.data.can_operate);

  const rows = members ?? (form.data ? [blankForm(form.data.blank, 0)] : []);
  const fieldProblems = serverError?.fields ?? {};
  const memberProblems = Object.entries(fieldProblems).filter(([key]) => key.startsWith("members["));
  const allProblems = Object.entries(fieldProblems);

  const nameValid = NAME_RE.test(deployment);
  const filledEntries = rows
    .map((member, index) => ({ member, index }))
    .filter(({ member }) => member.name.trim().length > 0);
  const filled = filledEntries.map(({ member }) => member);
  const canReview = nameValid && filled.length > 0;
  const safeActive = Math.min(active, Math.max(0, rows.length - 1));

  const removeMember = (index: number) => {
    const nextRows = rows.filter((_, at) => at !== index);
    setMembers(nextRows);
    setActive((current) => {
      if (current > index) return current - 1;
      return Math.min(current, nextRows.length - 1);
    });
  };

  if (form.isPending) {
    return (
      <div className="flex flex-col gap-6">
        <PageHead>
          <div>
            <h1>New deployment</h1>
            <PageSub>Name a deployment, configure its apps, and launch them together.</PageSub>
          </div>
          <PageActions>
            <Button variant="ghost" className="border border-border" asChild>
              <Link to="/apps">
                <X aria-hidden="true" />
                Cancel
              </Link>
            </Button>
          </PageActions>
        </PageHead>
        <DeployWizardSkeleton />
      </div>
    );
  }

  if (form.isError) {
    const message = form.error instanceof ApiError ? form.error.message : "Could not load the deploy form.";
    return (
      <EmptyState
        title={message}
        icon={<TriangleAlert aria-hidden="true" className="size-6" />}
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

  const { profiles, kinds, healths, max_members } = form.data;

  return (
    <div className="flex flex-col gap-6">
      <PageHead>
        <div>
          <h1>New deployment</h1>
          <PageSub>
            {step === 1 ? "Set a deployment slug." : null}
            {step === 2 ? `Configure apps for ${deployment}.` : null}
            {step === 3 ? `Review ${deployment} before deploying.` : null}
          </PageSub>
        </div>
        <PageActions>
          <Button variant="ghost" className="border border-border" asChild>
            <Link to="/apps">
              <X aria-hidden="true" />
              Cancel
            </Link>
          </Button>
        </PageActions>
      </PageHead>

      {readOnly ? (
        <div
          className="flex items-center gap-2.5 rounded-lg border border-border bg-surface-2/40 px-4 py-2.5 text-[12.5px] text-fg-2"
          role="status"
        >
          <Lock className="size-3.5 shrink-0 text-faint" aria-hidden="true" />
          <span>Read-only account. Operator or owner access required to deploy.</span>
        </div>
      ) : null}

      <Stepper
        step={step}
        deployment={deployment}
        canGoStep2={nameValid}
        canGoStep3={canReview}
        onSelect={(next) => setStep(next)}
      />

      {step === 1 ? (
        <StepName
          deployment={deployment}
          nameValid={nameValid}
          onDeploymentChange={setDeployment}
          onContinue={() => setStep(2)}
        />
      ) : null}

      {step === 2 ? (
        <StepApps
          rows={rows}
          active={safeActive}
          maxMembers={max_members}
          profiles={profiles}
          kinds={kinds}
          healths={healths}
          memberProblems={memberProblems}
          filledCount={filled.length}
          onSelect={setActive}
          onRemove={removeMember}
          onAdd={() => {
            setMembers([...rows, blankForm(form.data.blank, rows.length)]);
            setActive(rows.length);
          }}
          onMemberChange={(index, patch) =>
            setMembers(rows.map((row, at) => (at === index ? { ...row, ...patch } : row)))
          }
          onBack={() => setStep(1)}
          onReview={() => setStep(3)}
        />
      ) : null}

      {step === 3 ? (
        <StepReview
          deployment={deployment}
          filledCount={filled.length}
          entries={filledEntries}
          serverError={serverError}
          allProblems={allProblems}
          pending={create.isPending}
          disabled={create.isPending || !canReview || readOnly}
          onEdit={(index) => {
            setActive(index);
            setStep(2);
          }}
          onBack={() => setStep(2)}
          onDeploy={() =>
            create.mutate(
              {
                deployment,
                members: filled.map((member) => ({
                  form: { ...member, deployment },
                  env_text: "",
                })),
              },
              {
                onSuccess: (result) => {
                  void navigate({ to: "/apps", hash: `deploy-${result.deployment}` });
                },
              },
            )
          }
        />
      ) : null}
    </div>
  );
}
