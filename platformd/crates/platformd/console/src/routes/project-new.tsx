import { useMemo, useState } from "react";
import { Link, useNavigate } from "@tanstack/react-router";
import { ArrowLeft, TriangleAlert } from "lucide-react";

import { ApiError } from "@/api/client";
import type { ProjectSource } from "@/api/projects";
import {
  useCreateProject,
  useGithubBranches,
  useGithubInstallations,
  useGithubRepos,
  useGithubStatus,
  usePreviewProject,
} from "@/api/project-hooks";
import { useSession } from "@/api/hooks";
import { NAME_RE } from "@/lib/app-rules";
import { EmptyState, PageActions, PageHead, PageSub } from "@/components/page";
import { Notice } from "@/components/notice";
import { ContractStep } from "@/components/projects/project-contract-step";
import {
  BranchPathFields,
  InstallationPicker,
  RepoPicker,
  Step,
} from "@/components/projects/project-source-steps";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";

function slugFromRepo(fullName: string): string {
  const repoName = fullName.split("/")[1] ?? "";
  return repoName
    .toLowerCase()
    .replace(/[^a-z0-9-]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 32)
    .replace(/-+$/g, "");
}

export function ProjectNewPage() {
  const session = useSession();
  const status = useGithubStatus();
  const navigate = useNavigate();

  const [installationId, setInstallationId] = useState<number | null>(null);
  const [repo, setRepo] = useState("");
  const [branch, setBranch] = useState("");
  const [path, setPath] = useState("");
  const [name, setName] = useState("");
  const [nameTouched, setNameTouched] = useState(false);
  const [quotaMib, setQuotaMib] = useState("");
  const [quotaApps, setQuotaApps] = useState("");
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

  const canOperate = session.data?.can_operate ?? false;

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
          installation_id: activeInstallation,
        }
      : null;

  const previewError = preview.error instanceof ApiError ? preview.error : null;
  const createError = create.error instanceof ApiError ? create.error : null;
  const serverFields = { ...(previewError?.fields ?? {}), ...(createError?.fields ?? {}) };

  const nameProblem =
    name !== "" && !NAME_RE.test(name.trim())
      ? "Lowercase letters, digits, and dashes; 3-32 characters, starting with a letter."
      : null;
  const pathProblem =
    path.trim().startsWith("/") || path.trim().split("/").includes("..")
      ? "Path must be relative and must not contain '..'."
      : null;

  const fieldErrors: Record<string, string> = { ...serverFields };
  if (nameProblem) fieldErrors.name = nameProblem;
  if (pathProblem) fieldErrors.path = pathProblem;

  const currentSignature = source ? JSON.stringify(source) : null;
  const previewFresh =
    preview.data !== undefined &&
    previewedSignature !== null &&
    previewedSignature === currentSignature &&
    preview.data.errors.length === 0;

  const message = previewError?.message ?? createError?.message ?? null;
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
    if (!nameTouched) setName("");
  };

  const chooseRepo = (fullName: string) => {
    setRepo(fullName);
    const selected = repos.data?.repos.find((row) => row.full_name === fullName);
    setBranch(selected?.default_branch ?? "");
    setPreviewedSignature(null);
    if (!nameTouched) setName(slugFromRepo(fullName));
  };

  const runPreview = () => {
    if (!source || nameProblem || pathProblem) return;
    setPreviewedSignature(null);
    preview.mutate(source, {
      onSuccess: (_result, variables) => setPreviewedSignature(JSON.stringify(variables)),
    });
  };

  const submitCreate = (parsedMib?: number, parsedApps?: number) => {
    if (!source) return;
    create.mutate(
      {
        ...source,
        ...(parsedMib === undefined ? {} : { quota_mib: parsedMib }),
        ...(parsedApps === undefined ? {} : { quota_apps: parsedApps }),
      },
      {
        onSuccess: (result) => void navigate({ to: "/apps", hash: `deploy-${result.created}` }),
      },
    );
  };

  const runCreate = () => {
    if (!source || nameProblem || pathProblem) return;
    const parsedMib = quotaMib.trim() === "" ? undefined : Number(quotaMib);
    const parsedApps = quotaApps.trim() === "" ? undefined : Number(quotaApps);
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
    });
  };

  if (!canOperate) {
    return (
      <EmptyState
        title="Operator role required"
        icon={<TriangleAlert aria-hidden="true" className="size-6" />}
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
    return (
      <div className="flex flex-col gap-4">
        <Skeleton className="h-9 w-64" />
        <Skeleton className="h-40 w-full" />
        <Skeleton className="h-40 w-full" />
      </div>
    );
  }

  if (status.isError) {
    return (
      <EmptyState
        title={status.error instanceof ApiError ? status.error.message : "Could not check GitHub setup."}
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

  const stepFourDisabled = repo === "" || branch === "";

  return (
    <div className="flex min-w-0 w-full flex-col gap-5 sm:gap-6">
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
          <Button variant="default" asChild>
            <Link to="/apps">
              <ArrowLeft aria-hidden="true" />
              Cancel
            </Link>
          </Button>
        </PageActions>
      </PageHead>

      <div id="toasts" aria-live="polite" className="flex flex-col gap-2">
        {message ? (
          <Notice tone="error" onDismiss={dismissErrors}>
            {message}
          </Notice>
        ) : null}
      </div>

      <ol className="m-0 flex list-none flex-col gap-4 p-0">
        <li>
          <Step index={1} title="GitHub App" description="Select the installation that can read the repository.">
            <InstallationPicker
              configured={settingsConfigured}
              installUrl={status.data?.install_url ?? null}
              installations={installList}
              active={activeInstallation}
              onChoose={chooseInstallation}
              loading={installations.isPending}
              error={
                installations.isError
                  ? installations.error instanceof ApiError
                    ? installations.error.message
                    : "Could not load installations."
                  : null
              }
            />
          </Step>
        </li>

        <li>
          <Step
            index={2}
            title="Repository"
            description="Choose the repository that carries the contract."
            disabled={activeInstallation === null}
          >
            <RepoPicker
              repos={repoList}
              filtered={filteredRepos}
              filter={repoFilter}
              onFilterChange={setRepoFilter}
              value={repo}
              onChange={chooseRepo}
              loading={repos.isPending}
              error={
                repos.isError
                  ? repos.error instanceof ApiError
                    ? repos.error.message
                    : "Could not load repositories."
                  : null
              }
              loaded={repos.isSuccess}
              fieldError={fieldErrors.repo}
            />
          </Step>
        </li>

        <li>
          <Step
            index={3}
            title="Branch and path"
            description="The branch head is evaluated; the path is relative to the repository root."
            disabled={repo === ""}
          >
            <BranchPathFields
              branches={branches.data?.branches ?? []}
              branch={branch}
              onBranchChange={(value) => {
                setBranch(value);
                setPreviewedSignature(null);
              }}
              loading={branches.isPending}
              error={
                branches.isError
                  ? branches.error instanceof ApiError
                    ? branches.error.message
                    : "Could not load branches."
                  : null
              }
              path={path}
              onPathChange={(value) => {
                setPath(value);
                setPreviewedSignature(null);
              }}
              fieldErrors={fieldErrors}
            />
          </Step>
        </li>

        <li>
          <ContractStep
            disabled={stepFourDisabled}
            name={name}
            quotaMib={quotaMib}
            quotaApps={quotaApps}
            onName={(value) => {
              setName(value);
              setNameTouched(true);
              setPreviewedSignature(null);
            }}
            onQuotaMib={setQuotaMib}
            onQuotaApps={setQuotaApps}
            fieldErrors={fieldErrors}
            nameProblem={Boolean(nameProblem)}
            pathProblem={Boolean(pathProblem)}
            canPreview={Boolean(source)}
            previewing={preview.isPending}
            previewData={preview.data}
            previewStale={Boolean(preview.data) && previewedSignature !== currentSignature}
            previewFresh={previewFresh}
            creating={create.isPending}
            onPreview={runPreview}
            onCreate={runCreate}
          />
        </li>
      </ol>
    </div>
  );
}
