import { useState, type ReactNode } from "react";
import { Link, useNavigate } from "@tanstack/react-router";
import { ArrowLeft, LoaderCircle, RefreshCw, Trash2, TriangleAlert } from "lucide-react";

import { ApiError } from "@/api/client";
import { useSyncProject, useProject } from "@/api/project-hooks";
import { useSession } from "@/api/hooks";
import { isoTime, timeAgo } from "@/lib/time";
import { Notice } from "@/components/notice";
import { EmptyState, PageActions, PageHead, PageSub } from "@/components/page";
import { RemoveProjectDialog } from "@/components/projects/remove-project-dialog";
import { ProjectStateBadge } from "@/components/projects/project-state";
import { RoutePanel } from "@/components/projects/route-panel";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Skeleton } from "@/components/ui/skeleton";

function Fact({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="min-w-0">
      <dt className="text-[11px] font-medium uppercase tracking-[0.04em] text-faint">{label}</dt>
      <dd className="m-0 mt-0.5 truncate font-mono text-[12px] tabular-nums text-fg-2">{children}</dd>
    </div>
  );
}

export function ProjectDetailPage({ name }: { name: string }) {
  const session = useSession();
  const project = useProject(name);
  const sync = useSyncProject();
  const navigate = useNavigate();
  const [removing, setRemoving] = useState(false);
  const [dismissed, setDismissed] = useState<string | null>(null);
  const canOperate = session.data?.can_operate ?? false;

  if (project.isPending) {
    return (
      <div className="flex flex-col gap-4">
        <Skeleton className="h-9 w-64" />
        <Skeleton className="h-44 w-full" />
        <Skeleton className="h-44 w-full" />
      </div>
    );
  }

  if (project.isError) {
    return (
      <EmptyState
        title={project.error instanceof ApiError ? project.error.message : `Could not load ${name}.`}
        icon={<TriangleAlert aria-hidden="true" className="size-6" />}
        action={
          <Button asChild>
            <Link to="/projects">
              <ArrowLeft aria-hidden="true" />
              Back to projects
            </Link>
          </Button>
        }
      />
    );
  }

  const data = project.data;
  const status = data.status;
  const webApps = data.apps.filter((app) => app.kind === "web").map((app) => app.name);
  const syncFailure = sync.error instanceof ApiError ? sync.error.message : null;

  return (
    <div className="flex min-w-0 w-full flex-col gap-5 sm:gap-6">
      {removing ? (
        <RemoveProjectDialog
          name={data.name}
          onClose={() => setRemoving(false)}
          onDeleted={() => void navigate({ to: "/projects" })}
        />
      ) : null}

      <PageHead>
        <div className="min-w-0">
          <div className="mb-1 flex items-center gap-1.5 text-[12px] text-muted">
            <Link to="/projects" className="text-muted transition-colors hover:text-fg">
              Projects
            </Link>
            <span className="text-faint">/</span>
            <span className="font-mono text-fg-2">{data.name}</span>
          </div>
          <div className="flex min-w-0 flex-wrap items-center gap-2">
            <h1 className="break-words">{data.name}</h1>
            <ProjectStateBadge state={status.state} />
          </div>
          <PageSub>
            <span className="font-mono">{data.repo}</span> · <span className="font-mono">{data.branch}</span> ·{" "}
            <span className="font-mono">{data.path || "/"}</span>
          </PageSub>
        </div>

        {canOperate ? (
          <PageActions>
            <Button
              type="button"
              variant="default"
              size="sm"
              disabled={sync.isPending}
              onClick={() => sync.mutate(data.name)}
            >
              {sync.isPending ? (
                <LoaderCircle aria-hidden="true" className="motion-safe:animate-spin" />
              ) : (
                <RefreshCw aria-hidden="true" />
              )}
              {sync.isPending ? "Syncing…" : "Sync now"}
            </Button>
            <Button type="button" size="sm" variant="dangerQuiet" onClick={() => setRemoving(true)}>
              <Trash2 aria-hidden="true" />
              Remove
            </Button>
          </PageActions>
        ) : null}
      </PageHead>

      <div id="toasts" aria-live="polite" className="flex flex-col gap-2">
        {status.state === "stale" ? (
          <div
            role="status"
            className="rounded-control border border-[color-mix(in_srgb,var(--color-amber)_40%,var(--color-border))] bg-amber-soft px-4 py-3 text-[12.5px] text-fg-2"
          >
            <p className="m-0 font-medium text-amber">Last good deploy still running</p>
            <p className="m-0 mt-0.5">
              The latest sync failed, so the previous units are left untouched. Fix the contract or repository and sync
              again.
            </p>
          </div>
        ) : null}

        {status.last_error && dismissed !== status.last_error ? (
          <Notice tone="error" onDismiss={() => setDismissed(status.last_error)}>
            {status.last_error}
          </Notice>
        ) : null}

        {syncFailure ? (
          <Notice tone="error" onDismiss={() => sync.reset()}>
            {syncFailure}
          </Notice>
        ) : null}

        {sync.isSuccess ? (
          <Notice tone="notice" onDismiss={() => sync.reset()}>
            Sync queued. The result appears after the next reconcile tick.
          </Notice>
        ) : null}
      </div>

      <Card>
        <CardHeader>
          <CardTitle>Contract</CardTitle>
          <span className="font-mono text-[11px] text-muted">
            {status.commit ? status.commit.slice(0, 12) : "no commit yet"}
          </span>
        </CardHeader>
        <CardContent className="pt-3">
          <dl className="m-0 grid grid-cols-[repeat(auto-fit,minmax(9rem,1fr))] gap-x-4 gap-y-3">
            <Fact label="Repository">{data.repo}</Fact>
            <Fact label="Branch">{data.branch}</Fact>
            <Fact label="Path">{data.path || "/"}</Fact>
            <Fact label="Quota">
              {data.quota.mib} MiB · {data.quota.apps} apps
            </Fact>
            <Fact label="Evaluated">
              {status.evaluated_at ? (
                <time dateTime={isoTime(status.evaluated_at)} title={isoTime(status.evaluated_at)}>
                  {timeAgo(status.evaluated_at)}
                </time>
              ) : (
                "Never"
              )}
            </Fact>
            <Fact label="Installation">{data.installation_id ?? "—"}</Fact>
            <Fact label="Commit">
              <span title={status.commit ?? undefined}>{status.commit ?? "—"}</span>
            </Fact>
          </dl>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Apps</CardTitle>
          <span className="font-mono text-[11px] text-muted">{data.apps.length}</span>
        </CardHeader>
        <CardContent className="!p-0">
          {data.apps.length === 0 ? (
            <p className="m-0 px-4 py-4 text-[12.5px] text-muted">
              No apps have been derived yet. Sync the project after its contract evaluates.
            </p>
          ) : (
            <ul className="m-0 list-none divide-y divide-border p-0">
              {data.apps.map((app) => (
                <li key={app.name} className="flex min-w-0 flex-wrap items-center justify-between gap-x-3 gap-y-1 px-4 py-2.5">
                  <div className="flex min-w-0 items-center gap-2">
                    <Link
                      to="/apps/$name"
                      params={{ name: app.name }}
                      className="min-w-0 truncate font-mono text-[12.5px] font-medium text-fg no-underline hover:underline"
                    >
                      {app.name}
                    </Link>
                    <span className="shrink-0 rounded-control border border-border bg-surface-2/60 px-1.5 py-px font-mono text-[11px] text-muted">
                      {app.kind}
                    </span>
                  </div>
                  <div className="flex min-w-0 items-center gap-3">
                    <span className="shrink-0 font-mono text-[11px] tabular-nums text-faint">:{app.port}</span>
                    <span className="min-w-0 truncate font-mono text-[11.5px] text-muted" title={app.image}>
                      {app.image}
                    </span>
                  </div>
                </li>
              ))}
            </ul>
          )}
        </CardContent>
      </Card>

      <RoutePanel names={webApps} />
    </div>
  );
}
