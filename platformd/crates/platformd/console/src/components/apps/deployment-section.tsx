import { useState } from "react";
import { ChevronDown, Layers, LoaderCircle, Play, Square, Trash2 } from "lucide-react";

import { ApiError } from "@/api/client";
import type { DeploymentCard } from "@/api/client";
import { useDeploymentAction } from "@/api/hooks";
import { StatusDot } from "@/components/status-dot";
import { Button } from "@/components/ui/button";
import { MemberRow } from "./member-row";
import { RemoveDeploymentDialog } from "./remove-deployment-dialog";

export function DeploymentSection({ card, canOperate }: { card: DeploymentCard; canOperate: boolean }) {
  const [expanded, setExpanded] = useState(false);
  const [removing, setRemoving] = useState(false);
  const action = useDeploymentAction();

  const complete = card.running === card.total && card.total > 0;
  const anythingUp = card.running > 0;
  const failure = action.error instanceof ApiError ? action.error.message : null;
  const pendingAction = action.isPending ? action.variables?.action : null;
  const asleep = card.state === "asleep";
  const projectMember = card.members.find((app) => app.project);

  const contentId = `deploy-content-${card.name}`;

  return (
    <section
      id={`deploy-${card.name}`}
      data-state={card.state}
      data-expanded={expanded}
      className="min-w-0 overflow-hidden rounded-lg border border-border bg-bg data-[state=partial]:border-[color-mix(in_srgb,var(--color-amber)_45%,var(--color-border))]"
    >
      <div className="flex min-w-0 flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2/40 px-3 py-2.5 sm:px-4">
        <button
          type="button"
          aria-expanded={expanded}
          aria-controls={contentId}
          onClick={() => setExpanded((value) => !value)}
          className="flex min-w-0 flex-1 items-center gap-2 text-left outline-none focus-visible:ring-2 focus-visible:ring-ring"
        >
          <ChevronDown
            aria-hidden="true"
            className={`size-3.5 shrink-0 text-faint transition-transform duration-200 ${expanded ? "" : "-rotate-90"}`}
          />

          <Layers className="size-3.5 shrink-0 text-faint" aria-hidden="true" />

          <span className="min-w-0 truncate font-mono text-[13px] font-medium text-fg">{card.name}</span>

          <StatusDot lifecycle={card.state} />

          <span className="shrink-0 rounded-full border border-border bg-bg px-2 py-0.5 font-mono text-[11px] tabular-nums text-muted">
            {card.healthy}/{card.total} up
          </span>
        </button>

        {canOperate ? (
          <div className="flex shrink-0 items-center gap-1.5">
            <Button
              type="button"
              variant="ghost"
              size="sm"
              className="h-7 gap-1.5 border border-border bg-bg px-2 sm:px-2.5"
              disabled={complete || action.isPending}
              title={
                asleep
                  ? "Start every app in this deployment."
                  : complete
                    ? "Every app in this deployment is already up."
                    : undefined
              }
              onClick={() => action.mutate({ name: card.name, action: "start" })}
            >
              {pendingAction === "start" ? (
                <LoaderCircle className="size-3.5 motion-safe:animate-spin" />
              ) : (
                <Play className="size-3" />
              )}
              <span>Start</span>
            </Button>

            <Button
              type="button"
              variant="ghost"
              size="sm"
              className="h-7 gap-1.5 border border-border bg-bg px-2 sm:px-2.5"
              disabled={!anythingUp || action.isPending}
              title={anythingUp ? undefined : "Nothing in this deployment is running."}
              onClick={() => action.mutate({ name: card.name, action: "stop" })}
            >
              {pendingAction === "stop" ? (
                <LoaderCircle className="size-3.5 motion-safe:animate-spin" />
              ) : (
                <Square className="size-3" />
              )}
              <span>Stop</span>
            </Button>

            <Button
              type="button"
              variant="ghost"
              size="sm"
              className="h-7 gap-1.5 border border-border bg-bg px-2 text-muted hover:border-red/40 hover:text-red sm:px-2.5"
              disabled={action.isPending || Boolean(projectMember)}
              title={
                projectMember
                  ? `${projectMember.name} is defined by project ${projectMember.project}; remove it there.`
                  : `Delete every app in ${card.name}.`
              }
              onClick={() => setRemoving(true)}
            >
              <Trash2 className="size-3" aria-hidden="true" />
              <span>Remove</span>
            </Button>
          </div>
        ) : null}
      </div>

      {expanded ? (
        <div id={contentId}>
          {failure ? (
            <p
              className="m-0 border-b border-border bg-surface-2/60 px-3 py-2 text-[12px] text-red sm:px-4"
              role="alert"
            >
              {failure}
            </p>
          ) : null}

          <ul className="m-0 list-none divide-y divide-border p-0">
            {card.members.map((app) => (
              <MemberRow key={app.name} app={app} canOperate={canOperate} />
            ))}
          </ul>
        </div>
      ) : null}

      {removing ? (
        <RemoveDeploymentDialog
          name={card.name}
          apps={card.members.length}
          onClose={() => setRemoving(false)}
          onDeleted={() => setRemoving(false)}
        />
      ) : null}
    </section>
  );
}
