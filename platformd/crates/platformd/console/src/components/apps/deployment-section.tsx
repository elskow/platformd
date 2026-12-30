import { useEffect, useState } from "react";
import {
  ArrowsClockwise,
  CaretDown,
  CircleNotch,
  GitBranch,
  Play,
  SlidersHorizontal,
  Stack,
  Stop,
  TerminalWindow,
  Trash,
} from "@phosphor-icons/react";

import type { BuildStatus, DeploymentCard } from "@/api/client";
import { useDeploymentAction } from "@/api/hooks";
import { useSyncProject } from "@/api/project-hooks";
import { timeAgo } from "@/lib/time";
import { Notice } from "@/components/notice";
import { BuildLogPanel } from "@/components/projects/build-log-panel";
import { ProjectLimitsDialog } from "@/components/projects/project-limits-dialog";
import { PROJECT_STATE_HINTS, ProjectStateBadge } from "@/components/projects/project-state";
import { RemoveProjectDialog } from "@/components/projects/remove-project-dialog";
import { StatusDot } from "@/components/status-dot";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { useToast } from "@/components/ui/toast";
import { errorMessage } from "@/lib/errors";
import { isAttention } from "./filters";
import { MemberRow } from "./member-row";
import { RemoveDeploymentDialog } from "./remove-deployment-dialog";

function BuildChip({ build, onClick }: { build: BuildStatus; onClick?: () => void }) {
  if (build.state === "idle") return null;
  const label =
    build.state === "building"
      ? "building"
      : build.state === "succeeded"
        ? "built"
        : "build failed";
  const tone =
    build.state === "building"
      ? "border-amber-border bg-amber-soft text-amber"
      : build.state === "succeeded"
        ? "border-green-border bg-green-soft text-green"
        : "border-red-border bg-red-soft text-red";
  const className = `inline-flex shrink-0 items-center gap-1 rounded-full border px-2 py-0.5 font-mono text-[11px] font-medium ${tone}`;
  if (onClick) {
    return (
      <span
        role="button"
        tabIndex={0}
        title="Toggle build log"
        onClick={(event) => {
          event.stopPropagation();
          onClick();
        }}
        onKeyDown={(event) => {
          if (event.key === "Enter" || event.key === " ") {
            event.preventDefault();
            event.stopPropagation();
            onClick();
          }
        }}
        className={`${className} cursor-pointer transition-colors hover:border-border-strong`}
      >
        {build.state === "building" ? (
          <CircleNotch aria-hidden="true" className="size-3 shrink-0 motion-safe:animate-spin" />
        ) : (
          <TerminalWindow aria-hidden="true" className="size-3 shrink-0" />
        )}
        {label}
      </span>
    );
  }
  return (
    <span className={className}>
      {build.state === "building" ? (
        <CircleNotch aria-hidden="true" className="size-3 shrink-0 motion-safe:animate-spin" />
      ) : null}
      {label}
    </span>
  );
}

export function DeploymentSection({
  card,
  canOperate,
  defaultExpanded = false,
  targeted = false,
}: {
  card: DeploymentCard;
  canOperate: boolean;
  defaultExpanded?: boolean;
  targeted?: boolean;
}) {
  const proj = card.project;
  const activeBuild = proj?.build ?? null;
  const unhealthy =
    card.members.some((app) => isAttention(app.lifecycle)) ||
    proj?.state === "error" ||
    proj?.state === "stale" ||
    proj?.state === "pending";
  const [expanded, setExpanded] = useState(defaultExpanded || targeted || unhealthy);
  const [removing, setRemoving] = useState(false);
  const [editingLimits, setEditingLimits] = useState(false);
  const [dismissedError, setDismissedError] = useState<string | null>(null);
  const [showBuildLog, setShowBuildLog] = useState(activeBuild?.state === "building");
  const action = useDeploymentAction();
  const sync = useSyncProject();
  const toast = useToast();

  useEffect(() => {
    if (targeted || defaultExpanded) setExpanded(true);
  }, [targeted, defaultExpanded]);

  useEffect(() => {
    if (activeBuild?.state === "building") {
      setShowBuildLog(true);
    }
  }, [activeBuild?.state]);

  const complete = card.running === card.total && card.total > 0;
  const anythingUp = card.running > 0;
  const pendingAction = action.isPending ? action.variables?.action : null;
  const asleep = card.state === "asleep" || card.state === "frozen";

  const contentId = `deploy-content-${card.name}`;
  const streamUrl =
    showBuildLog && activeBuild && activeBuild.state !== "idle"
      ? `/api/projects/${encodeURIComponent(card.name)}/builds/${encodeURIComponent(activeBuild.id)}/logs/stream`
      : null;

  return (
    <section
      id={`deploy-${card.name}`}
      data-state={card.state}
      data-expanded={expanded}
      className="min-w-0 scroll-mt-16 overflow-hidden rounded-card border border-border bg-surface"
    >
      <div
        className={`flex min-w-0 flex-col items-stretch gap-2.5 bg-surface-2/50 px-4 py-2.5 sm:flex-row sm:flex-wrap sm:items-center sm:justify-between ${
          expanded ? "border-b border-border" : ""
        }`}
      >
        <button
          type="button"
          aria-expanded={expanded}
          aria-controls={contentId}
          onClick={() => setExpanded((value) => !value)}
          className="-mx-2 flex min-w-0 flex-1 cursor-pointer items-center gap-2 rounded-control px-2 py-1 text-left transition-colors duration-150 ease-quiet hover:bg-surface-3/60 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg"
        >
          <CaretDown
            aria-hidden="true"
            weight="bold"
            className={`size-3 shrink-0 text-faint transition-transform duration-150 ease-quiet ${expanded ? "" : "-rotate-90"}`}
          />

          {proj ? (
            <GitBranch className="size-3.5 shrink-0 text-faint" aria-hidden="true" />
          ) : (
            <Stack className="size-3.5 shrink-0 text-faint" aria-hidden="true" />
          )}

          <span className="flex min-w-0 flex-1 flex-wrap items-center gap-1.5">
            <span className="min-w-0 truncate font-mono text-[13px] font-semibold text-fg">
              {card.name}
            </span>

            <StatusDot lifecycle={card.state} />

            {proj ? <ProjectStateBadge state={proj.state} /> : null}

            {activeBuild ? (
              <BuildChip
                build={activeBuild}
                onClick={
                  canOperate && activeBuild.state !== "idle"
                    ? () => {
                        setExpanded(true);
                        setShowBuildLog((value) => !value);
                      }
                    : undefined
                }
              />
            ) : null}

            <Badge variant="neutral" className="bg-surface font-mono tabular-nums">
              {card.total > 0 ? `${card.healthy}/${card.total} up` : "0 apps"}
            </Badge>
          </span>
        </button>

        {canOperate ? (
          <div className="flex shrink-0 flex-wrap items-center gap-1.5">
            {proj ? (
              <>
                <Button
                  type="button"
                  variant="default"
                  size="sm"
                  onClick={() => setEditingLimits(true)}
                >
                  <SlidersHorizontal aria-hidden="true" />
                  <span>Limits</span>
                </Button>
                <Button
                  type="button"
                  variant="default"
                  size="sm"
                  disabled={sync.isPending}
                  onClick={() =>
                    sync.mutate(card.name, {
                      onSuccess: () => {
                        setExpanded(true);
                        toast.success(`Sync queued for ${card.name}.`);
                      },
                      onError: (error) => toast.error(errorMessage(error, `Could not sync ${card.name}.`)),
                    })
                  }
                >
                  {sync.isPending ? (
                    <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
                  ) : (
                    <ArrowsClockwise aria-hidden="true" />
                  )}
                  <span>{sync.isPending ? "Syncing…" : "Sync"}</span>
                </Button>
              </>
            ) : null}

            <Button
              type="button"
              variant="default"
              size="sm"
              disabled={complete || card.total === 0 || action.isPending}
              title={
                asleep
                  ? "Start every app in this deployment."
                  : complete
                    ? "Every app in this deployment is already up."
                    : undefined
              }
              onClick={() =>
                action.mutate(
                  { name: card.name, action: "start" },
                  {
                    onSuccess: () => toast.success(`Started ${card.name}.`),
                    onError: (error) => toast.error(errorMessage(error, `Could not start ${card.name}.`)),
                  },
                )
              }
            >
              {pendingAction === "start" ? (
                <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
              ) : (
                <Play aria-hidden="true" />
              )}
              <span>Start</span>
            </Button>

            <Button
              type="button"
              variant="default"
              size="sm"
              disabled={!anythingUp || action.isPending}
              title={anythingUp ? "Restart active apps in this deployment." : "Nothing in this deployment is running."}
              onClick={() =>
                action.mutate(
                  { name: card.name, action: "restart" },
                  {
                    onSuccess: () => toast.success(`Restarted ${card.name}.`),
                    onError: (error) => toast.error(errorMessage(error, `Could not restart ${card.name}.`)),
                  },
                )
              }
            >
              {pendingAction === "restart" ? (
                <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
              ) : (
                <ArrowsClockwise aria-hidden="true" />
              )}
              <span>Restart</span>
            </Button>

            <Button
              type="button"
              variant="default"
              size="sm"
              disabled={!anythingUp || action.isPending}
              title={anythingUp ? undefined : "Nothing in this deployment is running."}
              onClick={() =>
                action.mutate(
                  { name: card.name, action: "stop" },
                  {
                    onSuccess: () => toast.success(`Stopped ${card.name}.`),
                    onError: (error) => toast.error(errorMessage(error, `Could not stop ${card.name}.`)),
                  },
                )
              }
            >
              {pendingAction === "stop" ? (
                <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
              ) : (
                <Stop aria-hidden="true" />
              )}
              <span>Stop</span>
            </Button>

            <Button
              type="button"
              variant="dangerQuiet"
              size="sm"
              disabled={action.isPending}
              title={proj ? `Disconnect ${card.name} and stop its derived apps.` : `Delete every app in ${card.name}.`}
              onClick={() => setRemoving(true)}
            >
              <Trash aria-hidden="true" />
              <span>Remove</span>
            </Button>
          </div>
        ) : null}
      </div>

      {expanded ? (
        <div id={contentId}>
          {proj ? (
            <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1 border-b border-border bg-surface-2/30 px-4 py-2 font-mono text-[12px] text-muted">
              <span className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-0.5">
                <span className="truncate text-fg-2">{proj.repo}</span>
                <span>@{proj.branch}</span>
                {proj.path ? <span>/{proj.path}</span> : null}
                {proj.commit ? <span className="text-faint">({proj.commit.slice(0, 7)})</span> : null}
                {proj.build?.commit ? (
                  <span className="text-faint">build {proj.build.commit.slice(0, 7)}</span>
                ) : null}
              </span>
              <span className="flex shrink-0 items-center gap-3 text-[11px] tabular-nums text-faint">
                <span>
                  Quota {proj.quota_mib} MiB · {proj.quota_apps} apps
                </span>
                <span>{proj.evaluated_at ? `Synced ${timeAgo(proj.evaluated_at)}` : "Never evaluated"}</span>
                {canOperate && activeBuild && activeBuild.state !== "idle" ? (
                  <Button
                    type="button"
                    variant="default"
                    size="xs"
                    className="font-sans"
                    onClick={() => setShowBuildLog((value) => !value)}
                  >
                    <TerminalWindow aria-hidden="true" className="text-muted" />
                    <span>{showBuildLog ? "Hide log" : "Build log"}</span>
                  </Button>
                ) : null}
              </span>
            </div>
          ) : null}


          {proj?.last_error && dismissedError !== proj.last_error ? (
            <div className="border-b border-border p-3 px-4">
              <Notice tone="error" onDismiss={() => setDismissedError(proj.last_error ?? null)}>
                {proj.last_error}
              </Notice>
            </div>
          ) : proj?.build?.state === "failed" &&
            proj.build.error &&
            dismissedError !== proj.build.error ? (
            <div className="border-b border-border p-3 px-4">
              <Notice tone="error" onDismiss={() => setDismissedError(proj.build?.error ?? null)}>
                {proj.build.error}
              </Notice>
            </div>
          ) : proj?.state === "stale" ? (
            <p className="m-0 border-b border-border bg-amber-soft px-4 py-2 text-[12px] text-amber">
              {PROJECT_STATE_HINTS.stale}
            </p>
          ) : null}


          {card.members.length === 0 && proj ? (
            <p className="m-0 px-4 py-4 text-[13px] text-muted">
              {proj.state === "pending"
                ? "Evaluating flake contract and resolving image digests…"
                : "No apps active yet. Fix any repository issue above and click Sync."}
            </p>
          ) : (
            <ul className="m-0 list-none divide-y divide-border p-0">
              {card.members.map((app) => (
                <MemberRow key={app.name} app={app} canOperate={canOperate} />
              ))}
            </ul>
          )}

          {canOperate ? (
            <BuildLogPanel streamUrl={streamUrl} open={showBuildLog} />
          ) : null}
        </div>
      ) : null}

      {editingLimits && proj ? (
        <ProjectLimitsDialog
          name={card.name}
          project={proj}
          members={card.members}
          onClose={() => setEditingLimits(false)}
        />
      ) : null}

      {removing ? (
        proj ? (
          <RemoveProjectDialog
            name={card.name}
            onClose={() => setRemoving(false)}
            onDeleted={() => setRemoving(false)}
          />
        ) : (
          <RemoveDeploymentDialog
            name={card.name}
            apps={card.total}
            onClose={() => setRemoving(false)}
            onDeleted={() => setRemoving(false)}
          />
        )
      ) : null}
    </section>
  );
}
