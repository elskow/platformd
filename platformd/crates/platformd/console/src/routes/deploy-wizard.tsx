import { useState } from "react";
import { Link, useNavigate } from "@tanstack/react-router";
import { ArrowLeft, Lock, TriangleAlert, X } from "lucide-react";

import { api, ApiError, type ImportNotice } from "../api/client";
import { useCreateDeployment, useDeployForm, useImportCompose, useSession } from "../api/hooks";
import { DeployWizardSkeleton } from "@/components/deploy-wizard/skeleton";
import { StepApps } from "@/components/deploy-wizard/step-apps";
import { StepName } from "@/components/deploy-wizard/step-name";
import { StepReview } from "@/components/deploy-wizard/step-review";
import { Stepper } from "@/components/deploy-wizard/stepper";
import { EmptyState, PageActions, PageHead, PageSub } from "@/components/page";
import { Button } from "@/components/ui/button";
import { isPinnedImage, NAME_RE, validateAppFields } from "@/lib/app-rules";
import { membersToComposeYaml } from "@/lib/compose-export";
import { useUnsavedGuard } from "@/lib/use-unsaved-guard";
import { blankForm, type MemberForm } from "./member-form";

function parseMemberErrors(fields: Record<string, string>): Record<number, Record<string, string>> {
  const map: Record<number, Record<string, string>> = {};
  for (const [key, msg] of Object.entries(fields)) {
    const match = key.match(/^members\[(\d+)\]\.(.+)$/);
    if (!match) continue;
    const idx = Number(match[1]);
    const fieldKey = match[2];
    if (!fieldKey) continue;
    map[idx] ??= {};
    map[idx][fieldKey] = msg;
  }
  return map;
}

export function DeployWizardPage() {
  const session = useSession();
  const form = useDeployForm();
  const create = useCreateDeployment();
  const importCompose = useImportCompose();
  const navigate = useNavigate();

  const [deployment, setDeployment] = useState("");
  const [members, setMembers] = useState<MemberForm[] | null>(null);
  const [active, setActive] = useState(0);
  const [step, setStep] = useState<1 | 2 | 3>(1);
  const [step2Mode, setStep2Mode] = useState<"form" | "compose">("form");
  const [composeYaml, setComposeYaml] = useState("");
  const [composeDirty, setComposeDirty] = useState(false);
  const [composeErrors, setComposeErrors] = useState<ImportNotice[]>([]);
  const [importBanner, setImportBanner] = useState<{ count: number; warnings: ImportNotice[] } | null>(null);
  const [showErrors, setShowErrors] = useState(false);
  const [resolving, setResolving] = useState(false);
  const [clientFieldProblems, setClientFieldProblems] = useState<Record<string, string>>({});
  const [submittedDone, setSubmittedDone] = useState(false);

  const serverError = create.error instanceof ApiError ? create.error : null;
  const readOnly = Boolean(session.data && !session.data.can_operate);
  const usedPortsFromSpec = form.data?.used_ports ?? [];

  const rows = members ?? (form.data ? [blankForm(form.data.blank, usedPortsFromSpec)] : []);
  const dirty =
    !submittedDone &&
    (deployment.length > 0 ||
      composeYaml.trim().length > 0 ||
      rows.some((m) => m.name.trim() !== "" || m.image.trim() !== "" || m.env_text.trim() !== ""));
  useUnsavedGuard(dirty);

  const combinedServerFields = { ...(serverError?.fields ?? {}), ...clientFieldProblems };
  const serverByIndex = parseMemberErrors(combinedServerFields);
  const profiles = form.data?.profiles ?? [];

  const errorsByIndex: Record<number, Record<string, string>> = {};
  rows.forEach((row, index) => {
    const serverErrs = serverByIndex[index] ?? {};
    const clientErrs = showErrors && row.name.trim().length > 0 ? validateAppFields(row, profiles) : {};
    errorsByIndex[index] = { ...clientErrs, ...serverErrs };
  });

  const memberProblems = Object.entries(combinedServerFields).filter(([key]) => key.startsWith("members["));
  const allProblems = Object.entries(combinedServerFields);

  const nameValid = NAME_RE.test(deployment);
  const filledEntries = rows
    .map((member, index) => ({ member, index }))
    .filter(({ member }) => member.name.trim().length > 0);
  const filled = filledEntries.map(({ member }) => member);
  const canReview = nameValid && filled.length > 0;
  const safeActive = Math.min(active, Math.max(0, rows.length - 1));

  const allUsedPorts = [
    ...usedPortsFromSpec,
    ...rows.map((r) => Number(r.port)).filter((p) => Number.isInteger(p) && p > 0),
  ];

  const linkCandidatesFor = (index: number) => {
    const siblings = rows
      .filter((_, at) => at !== index)
      .map((r) => r.name.trim())
      .filter(Boolean);
    const sameDeploy = (form.data?.existing_apps ?? [])
      .filter((a) => a.deployment === deployment)
      .map((a) => a.name);
    return [...new Set([...siblings, ...sameDeploy])].sort();
  };

  const removeMember = (index: number) => {
    const nextRows = rows.filter((_, at) => at !== index);
    setMembers(nextRows);
    setActive((current) => (current > index ? current - 1 : Math.min(current, nextRows.length - 1)));
  };

  const parseComposeIntoForm = async (): Promise<MemberForm[] | null> => {
    setComposeErrors([]);
    try {
      const result = await importCompose.mutateAsync({ yaml: composeYaml, deployment });
      if (result.errors.length > 0) {
        setComposeErrors(result.errors);
        return null;
      }
      const nextRows: MemberForm[] = result.members.map((m) => ({
        name: m.name,
        kind: m.kind,
        health: m.health,
        links: m.links,
        deployment,
        profile: m.profile,
        image: m.image,
        port: m.port,
        target_port: m.target_port,
        command: m.command,
        mem: m.mem,
        cpu: m.cpu,
        idle_timeout: m.idle_timeout,
        cold_start_budget: m.cold_start_budget,
        health_path: m.health_path,
        env_file: m.env_text.trim().length > 0,
        volumes: m.volumes,
        backup_hour: "",
        backup_keep: "",
        env_text: m.env_text,
        expose_route: m.expose_route,
        route_host: m.route_host,
      }));
      setMembers(nextRows);
      setActive(0);
      setComposeDirty(false);
      setImportBanner({ count: nextRows.length, warnings: result.warnings });
      return nextRows;
    } catch (err) {
      const msg = err instanceof ApiError ? err.message : "Could not parse Compose YAML.";
      setComposeErrors([{ message: msg }]);
      return null;
    }
  };

  const handleModeChange = async (next: "form" | "compose") => {
    if (next === step2Mode) return;
    if (next === "compose") {
      if (!composeYaml.trim() && filled.length > 0) {
        setComposeYaml(membersToComposeYaml(deployment, rows, form.data?.dns_suffix ?? ""));
        setComposeDirty(false);
      }
      setComposeErrors([]);
      setStep2Mode("compose");
      return;
    }
    if (composeYaml.trim() && composeDirty) {
      const parsed = await parseComposeIntoForm();
      if (!parsed) return;
    }
    setStep2Mode("form");
  };

  const tryReview = async () => {
    if (step === 2 && step2Mode === "compose") {
      const parsed = await parseComposeIntoForm();
      if (!parsed || parsed.length === 0) return;
      setStep2Mode("form");
      setShowErrors(true);
      for (let idx = 0; idx < parsed.length; idx += 1) {
        const errs = validateAppFields(parsed[idx]!, profiles);
        if (Object.keys(errs).length > 0) {
          setActive(idx);
          return;
        }
      }
      setStep(3);
      return;
    }
    setShowErrors(true);
    for (const { member, index } of filledEntries) {
      const errs = validateAppFields(member, profiles);
      if (Object.keys(errs).length > 0) {
        setActive(index);
        return;
      }
    }
    setStep(3);
  };

  const deploy = async () => {
    setClientFieldProblems({});
    setResolving(true);
    try {
      const resolvedMembers = [...rows];
      for (const { index } of filledEntries) {
        const current = resolvedMembers[index];
        if (!current) continue;
        if (!isPinnedImage(current.image)) {
          try {
            const res = await api.resolveImage(current.image.trim());
            resolvedMembers[index] = { ...current, image: res.pinned };
          } catch (err) {
            const msg = err instanceof ApiError ? err.message : "Could not resolve image digest.";
            setClientFieldProblems({
              [`members[${index}].image`]: `${msg} Paste a repo:tag@sha256:... reference or add registry credentials.`,
            });
            setShowErrors(true);
            setActive(index);
            setStep(2);
            return;
          }
        }
      }
      setMembers(resolvedMembers);

      const payloadMembers = filledEntries.map(({ member, index }) => {
        const m = resolvedMembers[index] ?? member;
        return {
          form: {
            name: m.name.trim(),
            kind: m.kind,
            health: m.health,
            links: m.links,
            deployment,
            profile: m.profile,
            image: m.image.trim(),
            port: m.port.trim(),
            target_port: m.target_port.trim(),
            command: m.command.trim(),
            mem: m.mem.trim(),
            cpu: m.cpu.trim(),
            idle_timeout: m.idle_timeout.trim(),
            cold_start_budget: m.cold_start_budget.trim(),
            health_path: m.health_path.trim(),
            env_file: m.env_text.trim().length > 0,
            volumes: m.volumes,
            backup_hour: m.backup_hour.trim(),
            backup_keep: m.backup_keep.trim(),
          },
          env_text: m.env_text,
        };
      });

      const routesPayload = filledEntries
        .map(({ member, index }) => resolvedMembers[index] ?? member)
        .filter((m) => m.kind === "web" && m.expose_route)
        .map((m) => ({
          name: m.name.trim(),
          ...(m.route_host.trim() ? { host: m.route_host.trim() } : {}),
        }));

      const result = await create.mutateAsync({ deployment, members: payloadMembers, routes: routesPayload });
      setSubmittedDone(true);
      void navigate({ to: "/apps", hash: `deploy-${result.deployment}` });
    } catch (err) {
      if (err instanceof ApiError) {
        const parsed = parseMemberErrors(err.fields);
        const firstIdx = Object.keys(parsed).map(Number)[0];
        if (firstIdx !== undefined) {
          setShowErrors(true);
          setActive(firstIdx);
        }
      }
    } finally {
      setResolving(false);
    }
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

  const { kinds, max_members, existing_deployments } = form.data;

  return (
    <div className="flex flex-col gap-6">
      <PageHead>
        <div>
          <h1>New deployment</h1>
          <PageSub>
            {step === 1 ? "Choose a deployment slug or add to an existing deployment." : null}
            {step === 2 ? `Configure apps for ${deployment}. Image tags resolve to sha256 automatically.` : null}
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
        onSelect={(next) => {
          if (next === 3) void tryReview();
          else setStep(next);
        }}
      />

      {step === 1 ? (
        <StepName
          deployment={deployment}
          nameValid={nameValid}
          existingDeployments={existing_deployments}
          onDeploymentChange={setDeployment}
          onContinue={() => setStep(2)}
        />
      ) : null}

      {step === 2 ? (
        <StepApps
          mode={step2Mode}
          deployment={deployment}
          rows={rows}
          active={safeActive}
          dnsSuffix={form.data.dns_suffix ?? ""}
          maxMembers={max_members}
          profiles={profiles}
          kinds={kinds}
          usedPorts={allUsedPorts}
          fleetUsedPorts={usedPortsFromSpec}
          composeYaml={composeYaml}
          composeErrors={composeErrors}
          composeBusy={importCompose.isPending}
          importBanner={importBanner}
          linkCandidatesFor={linkCandidatesFor}
          errorsByIndex={errorsByIndex}
          memberProblems={memberProblems}
          filledCount={filled.length}
          onModeChange={(next) => void handleModeChange(next)}
          onComposeChange={(yaml) => {
            setComposeYaml(yaml);
            setComposeDirty(true);
            if (composeErrors.length > 0) setComposeErrors([]);
          }}
          onDismissBanner={() => setImportBanner(null)}
          onSelect={setActive}
          onRemove={removeMember}
          onAdd={() => {
            setMembers([...rows, blankForm(form.data.blank, allUsedPorts)]);
            setActive(rows.length);
          }}
          onMemberChange={(index, patch) => {
            setClientFieldProblems({});
            setMembers(rows.map((row, at) => (at === index ? { ...row, ...patch } : row)));
          }}
          onBack={() => setStep(1)}
          onReview={() => void tryReview()}
        />
      ) : null}

      {step === 3 ? (
        <StepReview
          deployment={deployment}
          dnsSuffix={form.data.dns_suffix ?? ""}
          filledCount={filled.length}
          entries={filledEntries}
          serverError={serverError}
          allProblems={allProblems}
          pending={resolving || create.isPending}
          pendingLabel={resolving ? "Resolving image digests…" : "Deploying…"}
          disabled={resolving || create.isPending || !canReview || readOnly}
          onEdit={(index) => {
            setActive(index);
            setStep(2);
          }}
          onBack={() => setStep(2)}
          onDeploy={() => void deploy()}
        />
      ) : null}
    </div>
  );
}
