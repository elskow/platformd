import { Layers, LoaderCircle, Play, Square } from "lucide-react";

import { ApiError } from "@/api/client";
import type { DeploymentCard } from "@/api/client";
import { useDeploymentAction } from "@/api/hooks";
import { StatusDot } from "@/components/status-dot";
import { Button } from "@/components/ui/button";
import { MemberRow } from "./member-row";

export function DeploymentSection({ card, canOperate }: { card: DeploymentCard; canOperate: boolean }) {
  const action = useDeploymentAction();
  const complete = card.running === card.total && card.total > 0;
  const anythingUp = card.running > 0;
  const failure = action.error instanceof ApiError ? action.error.message : null;
  const pendingAction = action.isPending ? action.variables?.action : null;
  const asleep = card.state === "asleep";

  return (
    <section
      id={`deploy-${card.name}`}
      data-state={card.state}
      className="scroll-mt-16 overflow-hidden rounded-lg border border-border bg-bg data-[state=partial]:border-[color-mix(in_srgb,var(--color-amber)_45%,var(--color-border))]"
    >
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-border bg-surface-2/40 px-4 py-2.5">
        <div className="flex min-w-0 flex-wrap items-center gap-2.5">
          <div className="flex min-w-0 items-center gap-2">
            <Layers className="size-3.5 shrink-0 text-faint" aria-hidden="true" />
            <h3 className="m-0 truncate font-mono text-[13px] font-medium text-fg">{card.name}</h3>
          </div>
          <StatusDot lifecycle={card.state} />
          <span className="inline-flex h-4.5 items-center rounded-full border border-border bg-bg px-2 font-mono text-[10.5px] tabular-nums text-muted">
            {card.healthy}/{card.total} up
          </span>
        </div>

        {canOperate ? (
          <div className="flex items-center gap-1.5">
            <Button
              type="button"
              variant="ghost"
              size="sm"
              className="h-7 gap-1.5 border border-border bg-bg px-2.5 text-[12px]"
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
                <LoaderCircle aria-hidden="true" className="size-3.5 motion-safe:animate-spin" />
              ) : (
                <Play aria-hidden="true" className="size-3" />
              )}
              Start
            </Button>
            <Button
              type="button"
              variant="ghost"
              size="sm"
              className="h-7 gap-1.5 border border-border bg-bg px-2.5 text-[12px]"
              disabled={!anythingUp || action.isPending}
              title={anythingUp ? undefined : "Nothing in this deployment is running."}
              onClick={() => action.mutate({ name: card.name, action: "stop" })}
            >
              {pendingAction === "stop" ? (
                <LoaderCircle aria-hidden="true" className="size-3.5 motion-safe:animate-spin" />
              ) : (
                <Square aria-hidden="true" className="size-3" />
              )}
              Stop
            </Button>
          </div>
        ) : null}
      </div>

      {failure ? (
        <p className="m-0 border-b border-border bg-surface-2/60 px-4 py-2 text-[12px] text-red" role="alert">
          {failure}
        </p>
      ) : null}

      <ul className="m-0 list-none divide-y divide-border p-0">
        {card.members.map((app) => (
          <MemberRow key={app.name} app={app} canOperate={canOperate} />
        ))}
      </ul>
    </section>
  );
}
