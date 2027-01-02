import { useEffect, useState } from "react";
import {
  ArrowSquareOut,
  ArrowsClockwise,
  CaretDown,
  CircleNotch,
  GitBranch,
  Play,
  Stack,
  TerminalWindow,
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
import { Button } from "@/components/ui/button";
import { useToast } from "@/components/ui/toast";
import { errorMessage } from "@/lib/errors";
import { DeploymentMenu } from "./deployment-menu";
import { isAttention } from "./filters";
import { MemberRow } from "./member-row";
import { RemoveDeploymentDialog } from "./remove-deployment-dialog";

function BuildChip({ build, onClick }: { build: BuildStatus; onClick?: () => void }) {
  if (build.state !== "building" && build.state !== "failed") return null;
  const label = build.state === "building" ? "building" : "build failed";
  const tone =
    build.state === "building"
      ? "border-amber-border bg-amber-soft text-amber"
      : "border-red-border bg-red-soft text-red";
  const className = `inline-flex min-h-6 shrink-0 items-center gap-1 rounded-full border px-2 py-0.5 font-mono text-[11px] font-medium ${tone}`;
  if (onClick) {
    return (
      <button
        type="button"
        title="Toggle build log"
        onClick={(event) => {
          event.stopPropagation();
          onClick();
        }}
        className={`${className} cursor-pointer transition-colors hover:border-border-strong [@media(max-width:820px)]:min-h-9 [@media(max-width:820px)]:px-2.5`}
      >
        {build.state === "building" ? (
          <CircleNotch aria-hidden="true" className="size-3 shrink-0 motion-safe:animate-spin" />
        ) : (
          <TerminalWindow aria-hidden="true" className="size-3 shrink-0" />
        )}
        {label}
      </button>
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
  enforceLimits = true,
}: {
  card: DeploymentCard;
  canOperate: boolean;
  defaultExpanded?: boolean;
  targeted?: boolean;
  enforceLimits?: boolean;
}) {
  const proj = card.project;
  const activeBuild = proj?.build ?? null;
  const hasBuildLog = Boolean(activeBuild && activeBuild.state !== "idle");
  const unhealthy =
    card.members.some((app) => isAttention(app.lifecycle)) ||
    proj?.state === "error" ||
    proj?.state === "stale" ||
    proj?.state === "pending";
  const idle = card.state === "asleep" || card.state === "stopped" || card.state === "frozen";
  const activeBuildAlert = activeBuild?.state === "building" || activeBuild?.state === "failed";
  const [expanded, setExpanded] = useState(
    defaultExpanded || targeted || unhealthy || activeBuildAlert || !idle,
  );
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
  const degradedCount = !idle && card.total > 0 && card.healthy < card.total;
  const primaryWeb = card.members.find((app) => app.kind === "web" && app.routed && app.url);

  const contentId = `deploy-content-${card.name}`;
  const streamUrl =
    showBuildLog && activeBuild && activeBuild.state !== "idle"
      ? `/api/projects/${encodeURIComponent(card.name)}/builds/${encodeURIComponent(activeBuild.id)}/logs/stream`
      : null;

  const triggerAction = (kind: "start" | "restart" | "stop") => {
    const pastTense = kind === "start" ? "Started" : kind === "restart" ? "Restarted" : "Stopped";
    action.mutate(
      { name: card.name, action: kind },
      {
        onSuccess: () => {
          if (kind === "start") setExpanded(true);
          toast.success(`${pastTense} ${card.name}.`);
        },
        onError: (error) => toast.error(errorMessage(error, `Could not ${kind} ${card.name}.`)),
      },
    );
  };

  const repoMeta = proj
    ? [
        proj.repo,
        `${proj.branch}${proj.path ? `/${proj.path}` : ""}`,
        proj.commit ? proj.commit.slice(0, 7) : null,
        proj.evaluated_at ? `synced ${timeAgo(proj.evaluated_at)}` : "never synced",
      ]
        .filter(Boolean)
        .join(" · ")
    : null;

  return (
    <section
      id={`deploy-${card.name}`}
      data-state={card.state}
      data-expanded={expanded}
      className="min-w-0 scroll-mt-16 overflow-hidden rounded-card border border-border bg-surface"
    >
      <div
        className={`flex min-w-0 items-center justify-between gap-3 bg-surface-2/35 px-3.5 py-2.5 transition-colors duration-150 ease-quiet hover:bg-surface-2/70 sm:px-4 ${
          expanded ? "border-b border-border" : ""
        }`}
      >
        <div className="flex min-w-0 flex-1 items-center gap-2">
          <button
            type="button"
            aria-expanded={expanded}
            aria-controls={contentId}
            onClick={() => setExpanded((value) => !value)}
            className="flex min-w-0 flex-1 cursor-pointer items-center gap-2.5 bg-transparent p-0 text-left focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-fg [@media(max-width:820px)]:min-h-11"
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

            <span className="flex min-w-0 flex-1 flex-col gap-0.5">
              <span className="flex min-w-0 flex-wrap items-center gap-x-2.5 gap-y-1">
                <span className="min-w-0 truncate font-mono text-[13px] font-semibold text-fg">
                  {card.name}
                </span>

                <StatusDot lifecycle={card.state} />

                {proj && proj.state !== "ready" ? <ProjectStateBadge state={proj.state} /> : null}

                <span
                  className={`font-mono text-[12px] tabular-nums ${
                    degradedCount ? "font-medium text-amber" : "text-faint"
                  }`}
                >
                  {degradedCount
                    ? `${card.healthy}/${card.total} up`
                    : `${card.total} ${card.total === 1 ? "app" : "apps"}`}
                </span>
              </span>

              {repoMeta ? (
                <span className="hidden truncate font-mono text-[12px] text-muted sm:block">
                  {repoMeta}
                </span>
              ) : null}
            </span>
          </button>

          {!expanded && primaryWeb?.url ? (
            <a
              href={primaryWeb.url}
              target="_blank"
              rel="noreferrer"
              onClick={(event) => event.stopPropagation()}
              title={`Open ${primaryWeb.url.replace(/^https?:\/\//, "")}`}
              className="hidden shrink-0 items-center gap-1 rounded-control px-2 py-1 font-mono text-[12px] text-muted no-underline transition-colors hover:bg-surface-2 hover:text-fg hover:underline sm:inline-flex"
            >
              <span className="max-w-[14rem] truncate">{primaryWeb.url.replace(/^https?:\/\//, "")}</span>
              <ArrowSquareOut aria-hidden="true" className="size-3 shrink-0 text-faint" />
            </a>
          ) : null}

          {activeBuild ? (
            <BuildChip
              build={activeBuild}
              onClick={
                canOperate && hasBuildLog
                  ? () => {
                      setExpanded(true);
                      setShowBuildLog((value) => !value);
                    }
                  : undefined
              }
            />
          ) : null}
        </div>

        {canOperate ? (
          <div className="flex shrink-0 items-center gap-1">
            {proj ? (
              <Button
                type="button"
                variant="default"
                size="sm"
                disabled={sync.isPending}
                onClick={(event) => {
                  event.stopPropagation();
                  sync.mutate(card.name, {
                    onSuccess: () => {
                      setExpanded(true);
                      toast.success(`Sync queued for ${card.name}.`);
                    },
                    onError: (error) => toast.error(errorMessage(error, `Could not sync ${card.name}.`)),
                  });
                }}
              >
                {sync.isPending ? (
                  <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
                ) : (
                  <ArrowsClockwise aria-hidden="true" />
                )}
                <span>{sync.isPending ? "Syncing…" : "Sync"}</span>
              </Button>
            ) : anythingUp ? (
              <Button
                type="button"
                variant="default"
                size="sm"
                disabled={action.isPending}
                onClick={(event) => {
                  event.stopPropagation();
                  triggerAction("restart");
                }}
              >
                {pendingAction === "restart" ? (
                  <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
                ) : (
                  <ArrowsClockwise aria-hidden="true" />
                )}
                <span>Restart</span>
              </Button>
            ) : (
              <Button
                type="button"
                variant="default"
                size="sm"
                disabled={card.total === 0 || action.isPending}
                onClick={(event) => {
                  event.stopPropagation();
                  triggerAction("start");
                }}
              >
                {pendingAction === "start" ? (
                  <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
                ) : (
                  <Play aria-hidden="true" className="translate-x-[1px]" />
                )}
                <span>Start</span>
              </Button>
            )}

            <DeploymentMenu
              name={card.name}
              isProject={Boolean(proj)}
              hasBuildLog={hasBuildLog}
              showBuildLog={showBuildLog}
              complete={complete}
              anythingUp={anythingUp}
              total={card.total}
              busy={action.isPending}
              onLimits={() => setEditingLimits(true)}
              onToggleBuildLog={() => {
                setExpanded(true);
                setShowBuildLog((value) => !value);
              }}
              onAction={triggerAction}
              onRemove={() => setRemoving(true)}
            />
          </div>
        ) : null}
      </div>

      {expanded ? (
        <div id={contentId} className="pd-accordion-in">
          {proj?.last_error && dismissedError !== proj.last_error ? (
            <div className="border-b border-border p-3 px-4">
              <Notice tone="error" className="rounded-control" onDismiss={() => setDismissedError(proj.last_error ?? null)}>
                {proj.last_error}
              </Notice>
            </div>
          ) : proj?.build?.state === "failed" &&
            proj.build.error &&
            dismissedError !== proj.build.error ? (
            <div className="border-b border-border p-3 px-4">
              <Notice tone="error" className="rounded-control" onDismiss={() => setDismissedError(proj.build?.error ?? null)}>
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
          enforceLimits={enforceLimits}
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
