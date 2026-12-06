import { useState, type ReactNode } from "react";
import { Link } from "@tanstack/react-router";
import { Boxes, FolderGit2, LoaderCircle, Plus, RefreshCw, Trash2 } from "lucide-react";

import { ApiError } from "@/api/client";
import type { ProjectRow } from "@/api/projects";
import { useProjects, useSyncProject } from "@/api/project-hooks";
import { useSession } from "@/api/hooks";
import { timeAgo } from "@/lib/time";
import { Notice } from "@/components/notice";
import { EmptyState, PageActions, PageHead, PageSub, RetryEmpty } from "@/components/page";
import { RemoveProjectDialog } from "@/components/projects/remove-project-dialog";
import { PROJECT_STATE_HINTS, ProjectStateBadge } from "@/components/projects/project-state";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader } from "@/components/ui/card";
import { Skeleton } from "@/components/ui/skeleton";

function Fact({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="min-w-0">
      <dt className="text-[11px] font-medium uppercase tracking-[0.04em] text-faint">{label}</dt>
      <dd className="m-0 mt-0.5 truncate font-mono text-[12px] tabular-nums text-fg-2">{children}</dd>
    </div>
  );
}

function ProjectCard({ project, canOperate }: { project: ProjectRow; canOperate: boolean }) {
  const sync = useSyncProject();
  const [removing, setRemoving] = useState(false);
  const [dismissed, setDismissed] = useState<string | null>(null);

  const status = project.status;
  const failure = sync.error instanceof ApiError ? sync.error.message : null;

  return (
    <Card>
      {removing ? (
        <RemoveProjectDialog
          name={project.name}
          onClose={() => setRemoving(false)}
          onDeleted={() => setRemoving(false)}
        />
      ) : null}

      <CardHeader>
        <div className="flex min-w-0 flex-wrap items-center gap-2">
          <Link
            to="/projects/$name"
            params={{ name: project.name }}
            className="min-w-0 truncate font-mono text-[13px] font-medium text-fg no-underline hover:underline"
          >
            {project.name}
          </Link>
          <ProjectStateBadge state={status.state} />
          {status.state === "stale" ? (
            <span className="text-[11.5px] text-muted">last good deploy still running</span>
          ) : null}
        </div>

        {canOperate ? (
          <div className="flex shrink-0 items-center gap-1.5">
            <Button
              type="button"
              size="sm"
              variant="ghost"
              className="border border-border bg-bg"
              disabled={sync.isPending}
              onClick={() => sync.mutate(project.name)}
            >
              {sync.isPending ? (
                <LoaderCircle aria-hidden="true" className="motion-safe:animate-spin" />
              ) : (
                <RefreshCw aria-hidden="true" />
              )}
              Sync now
            </Button>
            <Button type="button" size="sm" variant="dangerQuiet" onClick={() => setRemoving(true)}>
              <Trash2 aria-hidden="true" />
              Remove
            </Button>
          </div>
        ) : null}
      </CardHeader>

      <CardContent className="pt-3">
        <dl className="m-0 grid grid-cols-[repeat(auto-fit,minmax(9rem,1fr))] gap-x-4 gap-y-2">
          <Fact label="Repository">{project.repo}</Fact>
          <Fact label="Branch">{project.branch}</Fact>
          <Fact label="Path">{project.path || "/"}</Fact>
          <Fact label="Commit">{status.commit ? status.commit.slice(0, 12) : "—"}</Fact>
          <Fact label="Quota">
            {project.quota.mib} MiB · {project.quota.apps} apps
          </Fact>
          <Fact label="Apps">{project.apps.length}</Fact>
          <Fact label="Evaluated">
            {status.evaluated_at ? timeAgo(status.evaluated_at) : "Never"}
          </Fact>
        </dl>

        <div className="mt-3 flex flex-wrap items-center gap-x-3 gap-y-1 text-[12px] text-muted">
          <span className="inline-flex items-center gap-1.5">
            <Boxes aria-hidden="true" className="size-3.5 text-faint" />
            {project.apps.length === 1 ? "1 app" : `${project.apps.length} apps`}
          </span>
          {project.routed.length > 0 ? (
            <span className="min-w-0">
              Routed:{" "}
              <span className="font-mono text-fg-2">{project.routed.map((row) => row.host).join(", ")}</span>
            </span>
          ) : (
            <span className="text-faint">No routes</span>
          )}
        </div>

        {sync.isSuccess ? (
          <p className="m-0 mt-2 text-[12px] text-muted">Sync queued. It applies on the next reconcile tick.</p>
        ) : null}

        {failure ? (
          <p role="alert" className="m-0 mt-2 text-[12px] text-red">
            {failure}
          </p>
        ) : null}

        {status.last_error && dismissed !== status.last_error ? (
          <Notice tone="error" className="mt-3" onDismiss={() => setDismissed(status.last_error)}>
            {status.last_error}
          </Notice>
        ) : (
          status.state === "stale" && !status.last_error ? (
            <p className="m-0 mt-3 text-[12px] text-muted">{PROJECT_STATE_HINTS.stale}</p>
          ) : null
        )}
      </CardContent>
    </Card>
  );
}

export function ProjectsPage() {
  const session = useSession();
  const data = useProjects();
  const canOperate = session.data?.can_operate ?? false;

  return (
    <div className="flex min-w-0 w-full flex-col gap-5 sm:gap-6">
      <PageHead>
        <div className="min-w-0">
          <h1>Projects</h1>
          <PageSub>Repositories whose Nix flake defines their deployment contract.</PageSub>
        </div>
        {canOperate ? (
          <PageActions>
            <Button variant="primary" asChild>
              <Link to="/projects/new">
                <Plus aria-hidden="true" />
                Connect project
              </Link>
            </Button>
          </PageActions>
        ) : null}
      </PageHead>

      {data.isPending ? (
        <div className="flex flex-col gap-3" aria-hidden="true">
          <Skeleton className="h-10 w-full" />
          <Skeleton className="h-44 w-full" />
          <Skeleton className="h-44 w-full" />
        </div>
      ) : data.isError ? (
        <RetryEmpty
          message={data.error instanceof ApiError ? data.error.message : "Could not load projects."}
          onRetry={() => void data.refetch()}
        />
      ) : (
        <>
          <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1 rounded-control border border-border bg-surface px-4 py-2.5 text-[12px] text-muted">
            <span className="inline-flex items-center gap-2">
              <span>Local headroom</span>
              <span className="font-mono tabular-nums text-fg-2">
                {data.data.local_headroom.mib} MiB · {data.data.local_headroom.apps} apps
              </span>
            </span>
            <span className="text-faint">
              Budget {data.data.limits.budget_mib} MiB · {data.data.limits.max_apps} apps
            </span>
          </div>

          {data.data.projects.length === 0 ? (
            <EmptyState
              title="No projects connected"
              icon={<FolderGit2 aria-hidden="true" className="size-6" />}
              hint={
                canOperate
                  ? "Connect a repository with a deploy/flake.nix that exports the platformd contract."
                  : "No repository is connected yet. An operator can connect one."
              }
              action={
                canOperate ? (
                  <Button variant="primary" asChild>
                    <Link to="/projects/new">
                      <Plus aria-hidden="true" />
                      Connect project
                    </Link>
                  </Button>
                ) : undefined
              }
            />
          ) : (
            <div className="flex min-w-0 flex-col gap-3">
              {data.data.projects.map((project) => (
                <ProjectCard key={project.name} project={project} canOperate={canOperate} />
              ))}
            </div>
          )}
        </>
      )}
    </div>
  );
}
