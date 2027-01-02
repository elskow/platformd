import { Link, useNavigate } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import {
  ArrowLeft,
  ArrowsClockwise,
  CircleNotch,
  ClockCounterClockwise,
  Key,
  PencilSimple,
  Play,
  TerminalWindow,
  Trash,
  Warning,
} from "@phosphor-icons/react";

import { useApp, useDeploymentAction, useRestartWorkload, useRestoreApp, useRetry, useSession } from "../api/hooks";
import { DeleteAppDialog } from "@/components/env/delete-app-dialog";
import { ApiError } from "../api/client";
import { StatusDot } from "@/components/status-dot";
import { EmptyState, PageActions, PageBreadcrumb, PageHead, PageSub } from "@/components/page";
import { AppDetailSkeleton } from "@/components/app-detail/skeleton";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { useToast } from "@/components/ui/toast";
import { Facts } from "@/components/app-detail/facts";
import { LogsSection } from "@/components/app-detail/logs-section";
import { TerminalSection } from "@/components/app-detail/terminal-section";
import { DefinedByProject, ProjectBadge } from "@/components/projects/project-badge";
import { RoutePanel } from "@/components/projects/route-panel";
import { errorMessage } from "@/lib/errors";
import { handleTabListKeyDown } from "@/lib/a11y";

const BANNER_TONE: Record<string, string> = {
  running: "bg-green-soft/65",
  failed: "bg-red-soft/75",
  unconfigured: "bg-amber-soft/70",
  waking: "bg-amber-soft/70",
  stopped: "bg-surface-2/50",
  frozen: "bg-surface-2/50",
  asleep: "bg-surface-2/50",
};

export function AppDetailPage({ name }: { name: string }) {
  const session = useSession();
  const [paused, setPaused] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [panelTab, setPanelTab] = useState<"logs" | "terminal">("logs");
  const [logLines, setLogLines] = useState<50 | 200 | 500>(200);
  useEffect(() => {
    setPanelTab("logs");
  }, [name]);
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

  const data = app.data;
  const bannerTone = BANNER_TONE[data.lifecycle] ?? "bg-surface-2/50";

  return (
    <div className="flex min-h-0 flex-col [@media(min-width:821px)]:h-[calc(100dvh-8.5rem)] [@media(min-width:821px)]:overflow-hidden">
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

      <PageHead className="mb-5">
        <div>
          <PageBreadcrumb
            items={[
              { label: "Apps", to: "/apps" },
              { label: data.name, mono: true },
            ]}
          />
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
            {data.kind} app
            {data.port ? (
              <>
                {" "}· <span className="font-mono">:{data.port}</span>
              </>
            ) : null}
            {data.memory_mib != null && data.mem_limit_mib ? (
              <>
                {" "}· <span className="font-mono">{data.memory_mib}/{data.mem_limit_mib} MiB</span>
              </>
            ) : null}
            {(data.oom_kills ?? 0) > 0 ? (
              <Badge variant="amber" className="ml-2 font-mono">
                OOM kills: {data.oom_kills}
              </Badge>
            ) : null}
          </PageSub>
        </div>

        {canOperate ? (
          <PageActions>
            {data.project ? null : (
              <Button size="sm" asChild>
                <Link to="/apps/$name/edit" params={{ name: data.name }}>
                  <PencilSimple aria-hidden="true" />
                  Edit
                </Link>
              </Button>
            )}
            <Button size="sm" asChild>
              <Link to="/apps/$name/env" params={{ name: data.name }}>
                <Key aria-hidden="true" />
                Secrets
              </Link>
            </Button>
            {data.project ? null : (
              <Button type="button" size="sm" variant="dangerQuiet" onClick={() => setDeleting(true)}>
                <Trash aria-hidden="true" />
                Delete
              </Button>
            )}
          </PageActions>
        ) : null}
      </PageHead>

      {/* Overview Card: Flush Status Strip + 4-Column Metadata Grid */}
      <Card>
        <CardContent className="p-0">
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
                      <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
                    ) : (
                      <Play aria-hidden="true" className="translate-x-[1px]" />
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
                      <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
                    ) : (
                      <ClockCounterClockwise aria-hidden="true" />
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
                      <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
                    ) : (
                      <ArrowsClockwise aria-hidden="true" />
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
                    <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
                  ) : (
                    <ArrowsClockwise aria-hidden="true" />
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

      {canOperate ? (
        <div
          role="tablist"
          aria-label="App view"
          onKeyDown={(event) => handleTabListKeyDown(event, ["logs", "terminal"] as const, panelTab, setPanelTab)}
          className="mt-3 flex shrink-0 items-center gap-4 border-b border-border"
        >
          <button
            type="button"
            role="tab"
            aria-selected={panelTab === "logs"}
            tabIndex={panelTab === "logs" ? 0 : -1}
            onClick={() => setPanelTab("logs")}
            className={`-mb-px cursor-pointer border-b-2 bg-transparent pb-2 text-[13px] font-medium transition-colors [@media(max-width:820px)]:min-h-11 ${
              panelTab === "logs" ? "border-fg text-fg" : "border-transparent text-muted hover:text-fg"
            }`}
          >
            Logs
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={panelTab === "terminal"}
            tabIndex={panelTab === "terminal" ? 0 : -1}
            onClick={() => setPanelTab("terminal")}
            className={`-mb-px inline-flex cursor-pointer items-center gap-1.5 border-b-2 bg-transparent pb-2 text-[13px] font-medium transition-colors [@media(max-width:820px)]:min-h-11 ${
              panelTab === "terminal" ? "border-fg text-fg" : "border-transparent text-muted hover:text-fg"
            }`}
          >
            <TerminalWindow aria-hidden="true" className="size-3.5" />
            <span>Terminal</span>
          </button>
        </div>
      ) : null}

      {/* Full-Height Logs or Terminal Card */}
      {panelTab === "terminal" && canOperate ? (
        <TerminalSection app={data} canOperate={canOperate} />
      ) : (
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
      )}
    </div>
  );
}
