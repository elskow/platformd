import { Link, useNavigate } from "@tanstack/react-router";
import { Fragment, useState } from "react";
import {
  AlertCircle,
  ArrowLeft,
  ArrowRight,
  Boxes,
  Check,
  ChevronRight,
  Layers,
  LoaderCircle,
  Lock,
  Pencil,
  Plus,
  Rocket,
  TriangleAlert,
  X,
} from "lucide-react";

import { useDeployForm, useCreateDeployment, useSession } from "../api/hooks";
import { ApiError } from "../api/client";
import { MemberCard } from "./member-card";
import { blankForm, type MemberForm } from "./member-form";
import { EmptyState, PageActions, PageHead, PageSub } from "@/components/page";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";

const NAME_RE = /^[a-z][a-z0-9-]{2,31}[a-z0-9]$/;

const STEPS = [
  { id: 1 as const, label: "Name" },
  { id: 2 as const, label: "Apps" },
  { id: 3 as const, label: "Review" },
];

const REVIEW_GRID =
  "grid grid-cols-[minmax(0,1.25fr)_7rem_6rem_minmax(0,1.5fr)_5rem] items-center gap-x-4 gap-y-2 [@media(max-width:820px)]:flex [@media(max-width:820px)]:flex-col [@media(max-width:820px)]:items-stretch";

function DeployWizardSkeleton() {
  return (
    <div className="flex flex-col gap-6" aria-busy="true" aria-label="Loading the deploy form">
      <div className="flex items-center gap-3 border-b border-border pb-3">
        {[0, 1, 2].map((index) => (
          <div key={index} className="h-5 w-16 animate-pulse rounded bg-surface-2" />
        ))}
      </div>
      <div className="overflow-hidden rounded-lg border border-border bg-bg">
        <div className="border-b border-border bg-surface-2/40 px-4 py-3">
          <div className="h-3.5 w-32 animate-pulse rounded bg-surface-2" />
        </div>
        <div className="p-4">
          <div className="h-3 w-28 animate-pulse rounded bg-surface-2" />
          <div className="mt-2 h-8 w-full max-w-md animate-pulse rounded-control bg-surface-2" />
        </div>
        <div className="flex justify-end border-t border-border bg-surface-2/30 px-4 py-2.5">
          <div className="h-8 w-24 animate-pulse rounded-control bg-surface-2" />
        </div>
      </div>
    </div>
  );
}

function Stepper({
  step,
  deployment,
  canGoStep2,
  canGoStep3,
  onSelect,
}: {
  step: 1 | 2 | 3;
  deployment: string;
  canGoStep2: boolean;
  canGoStep3: boolean;
  onSelect: (next: 1 | 2 | 3) => void;
}) {
  return (
    <nav
      aria-label="Deployment steps"
      className="flex flex-wrap items-center justify-between gap-2 border-b border-border pb-3"
    >
      <ol className="m-0 flex list-none flex-wrap items-center gap-2 p-0">
        {STEPS.map((item, index) => {
          const isCurrent = step === item.id;
          const isDone = step > item.id;
          const canNavigate = item.id === 1 || (item.id === 2 && canGoStep2) || (item.id === 3 && canGoStep3);

          return (
            <Fragment key={item.id}>
              {index > 0 ? (
                <li aria-hidden="true" className="text-faint/70">
                  <ChevronRight className="size-3.5" />
                </li>
              ) : null}
              <li>
                <button
                  type="button"
                  disabled={!canNavigate || isCurrent}
                  aria-current={isCurrent ? "step" : undefined}
                  onClick={() => onSelect(item.id)}
                  className={`inline-flex items-center gap-2 rounded-control px-1.5 py-1 text-[12.5px] transition-colors duration-120 ease-quiet ${
                    isCurrent
                      ? "font-medium text-fg"
                      : canNavigate
                        ? "cursor-pointer text-muted hover:text-fg"
                        : "cursor-default text-faint"
                  }`}
                >
                  <span
                    className={`grid size-5 shrink-0 place-items-center rounded-full border font-mono text-[10.5px] font-medium ${
                      isCurrent
                        ? "border-fg bg-fg text-bg"
                        : isDone
                          ? "border-border bg-surface-2 text-fg"
                          : "border-border bg-bg text-faint"
                    }`}
                  >
                    {isDone ? <Check className="size-3" aria-hidden="true" /> : item.id}
                  </span>
                  <span>{item.label}</span>
                </button>
              </li>
            </Fragment>
          );
        })}
      </ol>

      <span className="font-mono text-[11px] text-faint">
        {deployment && step > 1 ? deployment : `Step ${step} of 3`}
      </span>
    </nav>
  );
}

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
        <form
          className="overflow-hidden rounded-lg border border-border bg-bg"
          onSubmit={(event) => {
            event.preventDefault();
            if (nameValid) setStep(2);
          }}
        >
          <div className="flex items-center justify-between gap-2 border-b border-border bg-surface-2/40 px-4 py-2.5">
            <div className="flex items-center gap-2">
              <Layers className="size-3.5 text-faint" aria-hidden="true" />
              <h2 className="m-0 text-[13px] font-medium tracking-[-0.01em] text-fg">Deployment</h2>
              <span className="inline-flex h-4.5 items-center rounded-full border border-border bg-bg px-2 font-mono text-[10.5px] text-muted">
                slug
              </span>
            </div>
            <span className="font-mono text-[11px] text-faint">lowercase · a–z, 0–9, -</span>
          </div>

          <div className="grid grid-cols-[minmax(0,1fr)_minmax(0,1.5fr)] items-start gap-x-6 gap-y-2 p-4 [@media(max-width:820px)]:grid-cols-1">
            <div className="flex flex-col gap-0.5 pt-1 [@media(max-width:820px)]:pt-0">
              <Label htmlFor="deployment-name" className="text-[12.5px] font-medium text-fg">
                Deployment name
              </Label>
              <span className="text-[11.5px] text-muted">Shared identifier for every app in this group.</span>
            </div>

            <div className="flex flex-col gap-1.5">
              <Input
                id="deployment-name"
                value={deployment}
                autoComplete="off"
                autoFocus
                placeholder="storefront"
                onChange={(event) => setDeployment(event.target.value.trim().toLowerCase())}
                className="h-8 bg-bg font-mono text-[12.5px]"
              />
              {deployment && !nameValid ? (
                <p className="m-0 flex items-center gap-1.5 text-[11.5px] text-red" role="alert">
                  <AlertCircle className="size-3.5 shrink-0" aria-hidden="true" />
                  <span>Start with a letter, end with a letter or number, 4–34 characters.</span>
                </p>
              ) : null}
            </div>
          </div>

          <div className="flex items-center justify-between gap-3 border-t border-border bg-surface-2/30 px-4 py-2.5">
            <span className="font-mono text-[11px] text-faint">
              {nameValid ? `deploy/${deployment}` : "4–34 chars"}
            </span>
            <Button type="submit" variant="primary" size="sm" className="h-8 gap-1.5" disabled={!nameValid}>
              Continue
              <ArrowRight aria-hidden="true" className="size-3.5" />
            </Button>
          </div>
        </form>
      ) : null}

      {step === 2 ? (
        <section className="overflow-hidden rounded-lg border border-border bg-bg">
          <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2/40 px-4 py-2.5">
            <div
              className="flex min-w-0 flex-wrap items-center gap-1.5"
              role="tablist"
              aria-label="Apps in this deployment"
            >
              {rows.map((member, index) => {
                const selected = index === safeActive;
                const named = member.name.trim().length > 0;
                const tabLabel = member.name.trim() || `app-${index + 1}`;
                return (
                  <div
                    key={index}
                    className={`inline-flex h-7 items-center rounded-control border transition-colors duration-120 ease-quiet ${
                      selected
                        ? "border-border bg-bg text-fg"
                        : "border-transparent bg-transparent text-muted hover:bg-surface-2/70 hover:text-fg"
                    }`}
                  >
                    <button
                      type="button"
                      role="tab"
                      aria-selected={selected}
                      onClick={() => setActive(index)}
                      className={`inline-flex h-full cursor-pointer items-center gap-1.5 bg-transparent pl-2.5 font-mono text-[12px] text-inherit ${
                        rows.length > 1 ? "pr-1.5" : "pr-2.5"
                      } ${selected ? "font-medium" : ""}`}
                    >
                      <span
                        className={`size-1.5 rounded-full ${named ? "bg-green" : "bg-faint/50"}`}
                        aria-hidden="true"
                      />
                      <span>{tabLabel}</span>
                    </button>
                    {rows.length > 1 ? (
                      <button
                        type="button"
                        aria-label={`Remove ${tabLabel}`}
                        onClick={() => removeMember(index)}
                        className="mr-1 grid size-4 cursor-pointer place-items-center rounded text-faint transition-colors hover:bg-surface-2 hover:text-red"
                      >
                        <X className="size-3" aria-hidden="true" />
                      </button>
                    ) : null}
                  </div>
                );
              })}
            </div>

            <div className="flex items-center gap-2.5">
              <span className="font-mono text-[11px] tabular-nums text-faint">
                {rows.length}/{max_members}
              </span>
              {rows.length < max_members ? (
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  className="h-7 gap-1 border border-border bg-bg px-2.5 text-[12px] text-fg-2 hover:text-fg"
                  onClick={() => {
                    setMembers([...rows, blankForm(form.data.blank, rows.length)]);
                    setActive(rows.length);
                  }}
                >
                  <Plus aria-hidden="true" className="size-3.5" />
                  Add app
                </Button>
              ) : null}
            </div>
          </div>

          <div className="bg-bg">
            {rows.map((member, index) => (
              <MemberCard
                key={index}
                member={member}
                index={index}
                active={index === safeActive}
                profiles={profiles}
                kinds={kinds}
                healths={healths}
                onChange={(patch) => setMembers(rows.map((row, at) => (at === index ? { ...row, ...patch } : row)))}
              />
            ))}
          </div>

          {memberProblems.length > 0 ? (
            <div className="border-t border-border bg-surface-2/60 px-4 py-2.5" role="alert">
              <ul className="m-0 flex list-none flex-col gap-1 p-0 text-[12px] text-red">
                {memberProblems.map(([key, message]) => (
                  <li key={key}>
                    <span className="font-mono">{key}</span>: {message}
                  </li>
                ))}
              </ul>
            </div>
          ) : null}

          <div className="flex flex-wrap items-center justify-between gap-3 border-t border-border bg-surface-2/30 px-4 py-2.5">
            <Button
              type="button"
              variant="ghost"
              size="sm"
              className="h-8 gap-1.5 text-[12px] text-muted hover:text-fg"
              onClick={() => setStep(1)}
            >
              <ArrowLeft aria-hidden="true" className="size-3.5" />
              Back
            </Button>
            <Button
              type="button"
              variant="primary"
              size="sm"
              className="h-8 gap-1.5"
              disabled={filled.length === 0}
              onClick={() => setStep(3)}
            >
              Review {filled.length} {filled.length === 1 ? "app" : "apps"}
              <ArrowRight aria-hidden="true" className="size-3.5" />
            </Button>
          </div>
        </section>
      ) : null}

      {step === 3 ? (
        <section className="overflow-hidden rounded-lg border border-border bg-bg">
          <div className="flex items-center justify-between gap-2 border-b border-border bg-surface-2/40 px-4 py-2.5">
            <div className="flex items-center gap-2">
              <Boxes className="size-3.5 text-faint" aria-hidden="true" />
              <h2 className="m-0 font-mono text-[13px] font-medium text-fg">{deployment}</h2>
              <span className="inline-flex h-4.5 items-center rounded-full border border-border bg-bg px-2 font-mono text-[10.5px] tabular-nums text-muted">
                {filled.length} {filled.length === 1 ? "app" : "apps"}
              </span>
            </div>
            <span className="font-mono text-[11px] text-faint">Starts together</span>
          </div>

          <div
            aria-hidden="true"
            className={`${REVIEW_GRID} border-b border-border bg-surface-2/20 px-4 py-1.5 text-[11px] font-medium text-faint [@media(max-width:820px)]:hidden`}
          >
            <span>App</span>
            <span>Kind</span>
            <span>Port</span>
            <span>Image</span>
            <span className="text-right">Edit</span>
          </div>

          <ul className="m-0 list-none divide-y divide-border p-0">
            {filledEntries.map(({ member, index }) => {
              const displayImage = member.image.replace(/@sha256:[0-9a-f]+$/i, "");
              return (
                <li
                  key={`${member.name}-${index}`}
                  className="px-4 py-3 transition-colors duration-120 ease-quiet hover:bg-surface-2/40"
                >
                  <div className={REVIEW_GRID}>
                    <span className="truncate font-mono text-[13px] font-medium text-fg">{member.name}</span>
                    <div>
                      <span className="inline-flex items-center rounded-control border border-border bg-surface-2/60 px-1.5 py-px font-mono text-[11px] text-muted">
                        {member.kind}
                      </span>
                    </div>
                    <span className="font-mono text-[12px] tabular-nums text-fg-2">:{member.port}</span>
                    <span title={member.image} className="truncate font-mono text-[11.5px] text-muted">
                      {displayImage || "No image set"}
                    </span>
                    <div className="flex justify-end [@media(max-width:820px)]:justify-start">
                      <Button
                        type="button"
                        variant="ghost"
                        size="sm"
                        className="h-7 gap-1 px-2 text-[12px] text-muted hover:text-fg"
                        onClick={() => {
                          setActive(index);
                          setStep(2);
                        }}
                      >
                        <Pencil className="size-3" aria-hidden="true" />
                        Edit
                      </Button>
                    </div>
                  </div>
                </li>
              );
            })}
          </ul>

          {serverError || allProblems.length > 0 ? (
            <div className="border-t border-border bg-surface-2/60 px-4 py-3" role="alert">
              {serverError ? (
                <p className="m-0 flex items-center gap-2 text-[12px] font-medium text-red">
                  <AlertCircle className="size-3.5 shrink-0" aria-hidden="true" />
                  <span>{serverError.message}</span>
                </p>
              ) : null}
              {allProblems.length > 0 ? (
                <ul className="m-0 mt-1.5 flex list-none flex-col gap-1 p-0 text-[12px] text-red">
                  {allProblems.map(([key, message]) => (
                    <li key={key}>
                      <span className="font-mono">{key}</span>: {message}
                    </li>
                  ))}
                </ul>
              ) : null}
            </div>
          ) : null}

          <div className="flex flex-wrap items-center justify-between gap-3 border-t border-border bg-surface-2/30 px-4 py-2.5">
            <Button
              type="button"
              variant="ghost"
              size="sm"
              className="h-8 gap-1.5 text-[12px] text-muted hover:text-fg"
              disabled={create.isPending}
              onClick={() => setStep(2)}
            >
              <ArrowLeft aria-hidden="true" className="size-3.5" />
              Back
            </Button>

            <Button
              type="button"
              variant="primary"
              size="sm"
              className="h-8 gap-1.5"
              disabled={create.isPending || !canReview || readOnly}
              onClick={() =>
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
            >
              {create.isPending ? (
                <LoaderCircle aria-hidden="true" className="size-3.5 motion-safe:animate-spin" />
              ) : (
                <Rocket aria-hidden="true" className="size-3.5" />
              )}
              {create.isPending ? "Deploying..." : `Deploy ${filled.length} ${filled.length === 1 ? "app" : "apps"}`}
            </Button>
          </div>
        </section>
      ) : null}
    </div>
  );
}
