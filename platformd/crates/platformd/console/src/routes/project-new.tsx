import { useMemo, useState } from "react";
import { Link, useNavigate } from "@tanstack/react-router";
import { ArrowLeft, Warning } from "@phosphor-icons/react";

import { ApiError, type ComponentOverrides } from "@/api/client";
import type { ProjectSource } from "@/api/projects";
import {
  useCreateProject,
  useGithubBranches,
  useGithubInstallations,
  useGithubRepos,
  useGithubStatus,
  usePreviewProject,
  useProjects,
} from "@/api/project-hooks";
import { useSession } from "@/api/hooks";
import { NAME_RE } from "@/lib/app-rules";
import { EmptyState } from "@/components/page";
import { ContractStep } from "@/components/projects/project-contract-step";
import { RepositoryStep } from "@/components/projects/repository-step";
import { SourceStep } from "@/components/projects/source-route-step";
import { ConnectRepoHeader, slugFromRepo, WizardFooter, WizardStepper } from "@/components/projects/new-wizard-chrome";
import { ProjectNewSkeleton } from "@/components/projects/new-skeleton";
import { Button } from "@/components/ui/button";
import { useToast } from "@/components/ui/toast";
import { errorMessage } from "@/lib/errors";

export function ProjectNewPage() {
  const session = useSession();
  const canOperate = session.data?.can_operate ?? false;
  const status = useGithubStatus(canOperate);
  const projectsQuery = useProjects();
  const navigate = useNavigate();
  const toast = useToast();

  const [step, setStep] = useState<1 | 2 | 3>(1);
  const [installationId, setInstallationId] = useState<number | null>(null);
  const [repo, setRepo] = useState("");
  const [branch, setBranch] = useState("");
  const [path, setPath] = useState("");
  const [name, setName] = useState("");
  const [nameTouched, setNameTouched] = useState(false);
  const [quotaMib, setQuotaMib] = useState("");
  const [quotaApps, setQuotaApps] = useState("");
  const [componentLimits, setComponentLimits] = useState<Record<string, { mem: string; cpu: string }>>({});
  const [repoFilter, setRepoFilter] = useState("");
  const [previewedSignature, setPreviewedSignature] = useState<string | null>(null);

  const settingsConfigured = status.data?.configured ?? false;
  const installations = useGithubInstallations(settingsConfigured);
  const installList = installations.data?.installations ?? [];
  const activeInstallation = installationId ?? status.data?.installation_id ?? installList[0]?.id ?? null;
  const repos = useGithubRepos(activeInstallation);
  const branches = useGithubBranches(activeInstallation, repo);
  const preview = usePreviewProject();
  const create = useCreateProject();
  const repoList = repos.data?.repos ?? [];

  const filteredRepos = useMemo(() => {
    const needle = repoFilter.trim().toLowerCase();
    if (!needle) return repoList;
    return repoList.filter((row) => row.full_name.toLowerCase().includes(needle));
  }, [repoList, repoFilter]);

  const source: ProjectSource | null =
    activeInstallation !== null && repo !== "" && branch !== "" && name !== ""
      ? {
          name: name.trim(),
          repo,
          branch,
          path: path.trim(),
        }
      : null;

  const previewError = preview.error instanceof ApiError ? preview.error : null;
  const createError = create.error instanceof ApiError ? create.error : null;
  const serverFields = {
    ...(previewError?.fields ?? {}),
    ...(createError?.fields ?? {}),
  };

  const nameProblem =
    name !== "" && !NAME_RE.test(name.trim())
      ? "Use 3–32 lowercase letters, digits, and dashes, starting with a letter."
      : null;

  const pathProblem =
    path.trim().startsWith("/") || path.trim().split("/").includes("..")
      ? "Path must be relative and must not contain '..'."
      : null;

  const fieldErrors: Record<string, string> = {
    ...serverFields,
  };

  if (nameProblem) fieldErrors.name = nameProblem;
  if (pathProblem) fieldErrors.path = pathProblem;

  const currentSignature = source ? JSON.stringify(source) : null;

  const previewFresh =
    preview.data !== undefined &&
    previewedSignature !== null &&
    previewedSignature === currentSignature &&
    preview.data.errors.length === 0;

  const dismissErrors = () => {
    preview.reset();
    create.reset();
  };

  const chooseInstallation = (id: number) => {
    setInstallationId(id);
    setRepo("");
    setBranch("");
    setRepoFilter("");
    setPreviewedSignature(null);
    dismissErrors();

    if (!nameTouched) setName("");
  };

  const chooseRepo = (fullName: string) => {
    setRepo(fullName);
    setRepoFilter("");

    const selected = repos.data?.repos.find((row) => row.full_name === fullName);

    setBranch(selected?.default_branch ?? "");
    setPreviewedSignature(null);
    dismissErrors();

    if (!nameTouched) setName(slugFromRepo(fullName));
  };

  const runPreview = () => {
    if (!source || nameProblem || pathProblem) return;

    setPreviewedSignature(null);

    preview.mutate(source, {
      onSuccess: (_result, variables) => {
        setPreviewedSignature(JSON.stringify(variables));
      },
      onError: (error) => {
        if (!(error instanceof ApiError && Object.keys(error.fields).length > 0)) {
          toast.error(errorMessage(error, "Could not preview this project."));
        }
      },
    });
  };

  const submitCreate = (parsedMib?: number, parsedApps?: number) => {
    if (!source) return;

    const components: Record<string, ComponentOverrides> = {};
    for (const [comp, val] of Object.entries(componentLimits)) {
      const entry: ComponentOverrides = {};
      if (val.mem.trim()) entry.mem = val.mem.trim();
      const cpu = Number(val.cpu.trim());
      if (val.cpu.trim() && Number.isFinite(cpu) && cpu > 0) entry.cpu = cpu;
      if (entry.mem || entry.cpu !== undefined) components[comp] = entry;
    }

    create.mutate(
      {
        ...source,
        ...(parsedMib === undefined ? {} : { quota_mib: parsedMib }),
        ...(parsedApps === undefined ? {} : { quota_apps: parsedApps }),
        ...(Object.keys(components).length > 0 ? { components } : {}),
      },
      {
        onSuccess: (result) => {
          toast.success(`Created project ${result.created}.`);
          void navigate({
            to: "/apps",
            hash: `deploy-${result.created}`,
          });
        },
        onError: (error) => {
          if (!(error instanceof ApiError && Object.keys(error.fields).length > 0)) {
            toast.error(errorMessage(error, "Could not create this project."));
          }
        },
      },
    );
  };

  const runCreate = () => {
    if (!source || nameProblem || pathProblem) return;

    const parsedMib = quotaMib.trim() === "" ? undefined : Number(quotaMib);
    const parsedApps = quotaApps.trim() === "" ? undefined : Number(quotaApps);

    if (parsedMib !== undefined && (!Number.isInteger(parsedMib) || parsedMib < 1)) {
      toast.error("Memory quota must be a positive integer (MiB).");
      return;
    }
    if (parsedApps !== undefined && (!Number.isInteger(parsedApps) || parsedApps < 1)) {
      toast.error("App quota must be a positive integer.");
      return;
    }

    if (previewFresh) {
      submitCreate(parsedMib, parsedApps);
      return;
    }

    setPreviewedSignature(null);

    preview.mutate(source, {
      onSuccess: (result, variables) => {
        setPreviewedSignature(JSON.stringify(variables));

        if (result.errors.length === 0) {
          submitCreate(parsedMib, parsedApps);
        }
      },
      onError: (error) => {
        if (!(error instanceof ApiError && Object.keys(error.fields).length > 0)) {
          toast.error(errorMessage(error, "Could not preview this project."));
        }
      },
    });
  };

  const hasInstallation = activeInstallation !== null;
  const hasRepo = repo !== "";
  const hasBranch = branch !== "";

  const branchesLoading = hasRepo && branches.isFetching && !branches.data;

  const canGoStep2 = hasInstallation && hasRepo;
  const canGoStep3 = canGoStep2 && hasBranch && !pathProblem && !branchesLoading;

  const canContinue = step === 1 ? canGoStep2 : step === 2 ? canGoStep3 : false;

  const goBack = () => {
    setStep((current) => Math.max(1, current - 1) as 1 | 2 | 3);
    dismissErrors();
  };

  const goNext = () => {
    if (!canContinue) return;

    setStep((current) => Math.min(3, current + 1) as 1 | 2 | 3);
    dismissErrors();
  };

  const goToStep = (next: 1 | 2 | 3) => {
    if (next >= step) return;
    if (next === 2 && !canGoStep2) return;
    if (next === 3 && !canGoStep3) return;

    setStep(next);
    dismissErrors();
  };

  if (session.isPending) {
    return <ProjectNewSkeleton />;
  }

  if (!canOperate) {
    return (
      <EmptyState
        title="Operator role required"
        icon={<Warning aria-hidden="true" className="size-6" />}
        hint="Connecting a repository writes apps.yaml and requires the operator role."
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

  if (status.isPending) {
    return <ProjectNewSkeleton />;
  }

  if (status.isError) {
    return (
      <EmptyState
        title={status.error instanceof ApiError ? status.error.message : "Could not check GitHub setup."}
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

  return (
    <div className="flex min-w-0 w-full flex-col gap-5 pb-12">
      {/* Original header concept preserved */}

      <ConnectRepoHeader />

      {/* Three-step wizard */}

      <WizardStepper step={step} canGoStep2={canGoStep2} canGoStep3={canGoStep3} onSelect={goToStep} />

      {step === 1 ? (
        <RepositoryStep
          completed={canGoStep2}
          settingsConfigured={settingsConfigured}
          installUrl={status.data?.install_url ?? null}
          installations={installations}
          installList={installList}
          activeInstallation={activeInstallation}
          chooseInstallation={chooseInstallation}
          repos={repos}
          repoList={repoList}
          filteredRepos={filteredRepos}
          repoFilter={repoFilter}
          setRepoFilter={setRepoFilter}
          repo={repo}
          chooseRepo={chooseRepo}
          hasInstallation={hasInstallation}
          hasRepo={hasRepo}
          fieldErrors={fieldErrors}
        />
      ) : null}


      {step === 2 ? (
        <SourceStep
          completed={canGoStep3}
          repo={repo}
          branches={branches}
          branch={branch}
          onBranchChange={(value) => {
            setBranch(value);
            setPreviewedSignature(null);
            dismissErrors();
          }}
          hasRepo={hasRepo}
          branchesLoading={branchesLoading}
          path={path}
          onPathChange={(value) => {
            setPath(value);
            setPreviewedSignature(null);
            dismissErrors();
          }}
          fieldErrors={fieldErrors}
        />
      ) : null}


      {/* STEP 3: Review */}

      {step === 3 ? (
        <ContractStep
          disabled={!hasRepo || !hasBranch}
          name={name}
          quotaMib={quotaMib}
          quotaApps={quotaApps}
          defaultQuotaMib={projectsQuery.data?.default_quota?.mib ?? 256}
          defaultQuotaApps={projectsQuery.data?.default_quota?.apps ?? 4}
          maxQuotaMib={projectsQuery.data?.limits.budget_mib ?? 1024}
          maxQuotaApps={projectsQuery.data?.limits.max_apps ?? 12}
          componentLimits={componentLimits}
          onComponentLimit={(component, patch) => {
            setComponentLimits((prev) => ({
              ...prev,
              [component]: {
                ...(prev[component] ?? { mem: "128MiB", cpu: "0.25" }),
                ...patch,
              },
            }));
          }}
          onName={(value) => {
            setName(value);
            setNameTouched(true);
            setPreviewedSignature(null);
            dismissErrors();
          }}
          onQuotaMib={(value) => {
            setQuotaMib(value);
            dismissErrors();
          }}
          onQuotaApps={(value) => {
            setQuotaApps(value);
            dismissErrors();
          }}
          fieldErrors={fieldErrors}
          nameProblem={Boolean(nameProblem)}
          pathProblem={Boolean(pathProblem)}
          canPreview={Boolean(source)}
          previewing={preview.isPending}
          previewData={preview.data}
          previewStale={Boolean(preview.data) && previewedSignature !== currentSignature}
          previewFresh={previewFresh}
          creating={create.isPending}
          onBack={goBack}
          onPreview={runPreview}
          onCreate={runCreate}
        />
      ) : null}

      <WizardFooter
        step={step}
        canContinue={canContinue}
        onBack={goBack}
        onNext={goNext}
      />


    </div>
  );
}
