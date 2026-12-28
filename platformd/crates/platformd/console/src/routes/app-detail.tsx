import { Link, useNavigate } from "@tanstack/react-router";
import { useState } from "react";
import {
  ArrowLeft,
  History,
  KeyRound,
  LoaderCircle,
  Pencil,
  Play,
  RotateCw,
  Trash2,
  TriangleAlert,
} from "lucide-react";

import { useApp, useDeploymentAction, useRestartWorkload, useRestoreApp, useRetry, useSession } from "../api/hooks";
import { DeleteAppDialog } from "@/components/env/delete-app-dialog";
import { ApiError } from "../api/client";
import { StatusDot } from "@/components/status-dot";
import { EmptyState, PageActions, PageHead, PageSub } from "@/components/page";
import { AppDetailSkeleton } from "@/components/app-detail/skeleton";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { useToast } from "@/components/ui/toast";
import { Facts } from "@/components/app-detail/facts";
import { LogsSection } from "@/components/app-detail/logs-section";
import { DefinedByProject, ProjectBadge } from "@/components/projects/project-badge";
import { RoutePanel } from "@/components/projects/route-panel";
import { errorMessage } from "@/lib/errors";

const BANNER_TONE: Record<string, string> = {
  running: "bg-green-soft/65",
  failed: "bg-red-soft/75",
  unconfigured: "bg-amber-soft/70",
  waking: "bg-amber-soft/70",
  stopped: "bg-surface-2/45",
  frozen: "bg-surface-2/45",
  asleep: "bg-surface-2/45",
};

export function AppDetailPage({ name }: { name: string }) {
  const session = useSession();
  const [paused, setPaused] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [logLines, setLogLines] = useState<50 | 200 | 500>(200);
  const toast = useToast();
  const app = useApp(name, !paused, logLines);
  const retry = useRetry();
  const restart = useRestartWorkload();
  const restore = useRestoreApp();
  const deployAction = useDeploymentAction();
  const navigate = useNavigate();
  const canOperate = session.data?.can_operate ?? false;

  if (app.isPending) return <AppDetailSkeleton name={name} />;

  if (app.isError) {
    const message =
      app.error instanceof ApiError
        ? app.error.status === 404
          ? "App not found."
          : app.error.message
        : `Could not load ${name}.`;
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

  const data = app.data;
  const bannerTone = BANNER_TONE[data.lifecycle] ?? "bg-surface-2/45";

  return (
    <div className="flex h-[calc(100dvh-6.5rem)] min-h-0 flex-col overflow-hidden">
      {deleting ? (
        <DeleteAppDialog
          name={data.name}
          onClose={() => setDeleting(false)}
          onDeleted={() => {
            toast.success(`${data.name} deleted.`);
            void navigate({ to: "/apps" });
          }}
        />
      ) : null}

      <PageHead>
        <div>
          <div className="mb-1 flex items-center gap-1.5 text-[12px] text-muted">
            <Link to="/apps" className="text-muted transition-colors hover:text-fg">
              Apps
            </Link>
            <span className="text-faint">/</span>
            <span className="font-mono text-fg-2">{data.name}</span>
          </div>
          <div className="flex min-w-0 flex-wrap items-center gap-2">
            <h1>{data.name}</h1>
            {data.project ? <ProjectBadge /> : null}
          </div>
          <PageSub>
            {data.project ? (
              <>
                <DefinedByProject project={data.project} /> ·{" "}
              </>
            ) : null}
            {data.kind} app · <span className="font-mono">:{data.port}</span>
            {data.memory_mib != null && data.mem_limit_mib ? (
              <>
                {" "}· <span className="font-mono">{data.memory_mib}/{data.mem_limit_mib} MiB</span>
              </>
            ) : null}
            {(data.oom_kills ?? 0) > 0 ? (
              <span className="ml-2 inline-flex h-5 items-center rounded-full border border-amber/40 bg-amber-soft px-2 font-mono text-[11px] font-medium text-amber">
                OOM kills: {data.oom_kills}
              </span>
            ) : null}
          </PageSub>
        </div>

        {canOperate ? (
          <PageActions>
            {data.project ? null : (
              <Button size="sm" asChild>
                <Link to="/apps/$name/edit" params={{ name: data.name }}>
                  <Pencil aria-hidden="true" />
                  Edit
                </Link>
              </Button>
            )}
            <Button size="sm" asChild>
              <Link to="/apps/$name/env" params={{ name: data.name }}>
                <KeyRound aria-hidden="true" />
                Secrets
              </Link>
            </Button>
            {data.project ? null : (
              <Button type="button" size="sm" variant="dangerQuiet" onClick={() => setDeleting(true)}>
                <Trash2 aria-hidden="true" />
                Delete
              </Button>
            )}
          </PageActions>
        ) : null}
      </PageHead>

      {/* Overview Card: Flush Status Strip + 4-Column Metadata Grid */}
      <Card className="overflow-hidden !p-0">
        <CardContent className="!p-0">
          <div
            className={`flex flex-wrap items-center justify-between gap-3 border-b border-border px-4 py-3 ${bannerTone}`}
          >
            <div className="min-w-0">
              <div className="flex flex-wrap items-center gap-2.5">
                <StatusDot lifecycle={data.lifecycle} />
                {data.detail ? <span className="text-[13px] font-medium text-fg">{data.detail}</span> : null}
              </div>
              {data.remedy ? <p className="m-0 mt-1 text-[12px] text-muted">{data.remedy}</p> : null}
            </div>

            {canOperate ? (
              <div className="flex flex-wrap items-center gap-2">
                {data.lifecycle === "stopped" && data.deployment ? (
                  <Button
                    type="button"
                    size="sm"
                    disabled={deployAction.isPending}
                    onClick={() =>
                      deployAction.mutate(
                        { name: data.deployment!, action: "start" },
                        {
                          onSuccess: () => toast.success(`Started ${data.deployment}.`),
                          onError: (error) => toast.error(errorMessage(error, `Could not start ${data.deployment}.`)),
                        },
                      )
                    }
                  >
                    {deployAction.isPending ? (
                      <LoaderCircle aria-hidden="true" className="motion-safe:animate-spin" />
                    ) : (
                      <Play aria-hidden="true" />
                    )}
                    Start {data.deployment}
                  </Button>
                ) : null}
                {data.has_lastgood && data.lifecycle === "failed" ? (
                  <Button
                    type="button"
                    size="sm"
                    disabled={restore.isPending}
                    onClick={() =>
                      restore.mutate(data.name, {
                        onSuccess: (res) => toast.success(res.notice),
                        onError: (error) => toast.error(errorMessage(error, `Could not restore ${data.name}.`)),
                      })
                    }
                  >
                    {restore.isPending ? (
                      <LoaderCircle aria-hidden="true" className="motion-safe:animate-spin" />
                    ) : (
                      <History aria-hidden="true" />
                    )}
                    Restore last good
                  </Button>
                ) : null}
                {data.lifecycle === "running" || data.lifecycle === "waking" ? (
                  <Button
                    type="button"
                    size="sm"
                    disabled={restart.isPending}
                    onClick={() =>
                      restart.mutate(data.name, {
                        onSuccess: () => toast.success(`Restarted ${data.name}.`),
                        onError: (error) => toast.error(errorMessage(error, `Could not restart ${data.name}.`)),
                      })
                    }
                  >
                    {restart.isPending ? (
                      <LoaderCircle aria-hidden="true" className="motion-safe:animate-spin" />
                    ) : (
                      <RotateCw aria-hidden="true" />
                    )}
                    Restart
                  </Button>
                ) : null}
                <Button
                  type="button"
                  size="sm"
                  disabled={retry.isPending}
                  onClick={() =>
                    retry.mutate(data.name, {
                      onSuccess: () => toast.success(`Retried ${data.name}.`),
                      onError: (error) => toast.error(errorMessage(error, `Could not retry ${data.name}.`)),
                    })
                  }
                >
                  {retry.isPending ? (
                    <LoaderCircle aria-hidden="true" className="motion-safe:animate-spin" />
                  ) : (
                    <RotateCw aria-hidden="true" />
                  )}
                  Retry
                </Button>
              </div>
            ) : null}
          </div>

          <Facts app={data} />
        </CardContent>
      </Card>

      {data.kind === "web" ? (
        <RoutePanel names={[data.name]} className="mt-3 shrink-0" />
      ) : null}

      {/* Full-Height Logs Card */}
      <LogsSection
        app={data}
        paused={paused}
        logLines={logLines}
        onLogLinesChange={setLogLines}
        onToggle={() => setPaused((on) => !on)}
        canOperate={canOperate}
        onRetry={() =>
          retry.mutate(data.name, {
            onError: (error) => toast.error(errorMessage(error, `Could not retry ${data.name}.`)),
          })
        }
        retrying={retry.isPending}
      />
    </div>
  );
}
