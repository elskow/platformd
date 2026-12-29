import type { ProjectState } from "@/api/projects";
import { cn } from "@/lib/utils";

export const PROJECT_STATE_HINTS: Record<ProjectState, string> = {
  pending: "The project has not completed a sync yet.",
  ready: "The contract was evaluated and deployed.",
  stale: "The last sync failed; the last good deploy is still running.",
  error: "The last sync failed.",
};

const STYLES: Record<ProjectState, string> = {
  pending: "border-border bg-surface-2 text-muted",
  ready: "border-green-border bg-green-soft text-green",
  stale: "border-amber-border bg-amber-soft text-amber",
  error: "border-red-border bg-red-soft text-red",
};

export function ProjectStateBadge({ state }: { state: ProjectState }) {
  return (
    <span
      title={PROJECT_STATE_HINTS[state]}
      className={cn(
        "inline-flex shrink-0 items-center rounded-full border px-2 py-0.5 font-mono text-[11px] font-medium",
        STYLES[state],
      )}
    >
      {state}
    </span>
  );
}
