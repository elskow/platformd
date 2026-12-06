import { Link } from "@tanstack/react-router";
import { ShieldAlert } from "lucide-react";

import { Button } from "@/components/ui/button";

export function ProjectBadge() {
  return (
    <span className="inline-flex shrink-0 items-center rounded-control border border-border bg-surface-2 px-1.5 py-px text-[10.5px] font-medium text-muted">
      project
    </span>
  );
}

export function DefinedByProject({ project, className = "" }: { project: string; className?: string }) {
  return (
    <span className={className}>
      Defined by{" "}
      <Link
        to="/projects/$name"
        params={{ name: project }}
        className="font-mono text-muted underline decoration-border underline-offset-4 transition-colors hover:text-fg"
      >
        {project}
      </Link>
    </span>
  );
}

export function ManagedByProjectBanner({ project }: { project: string }) {
  return (
    <div
      role="status"
      className="mb-4 flex flex-wrap items-center justify-between gap-2 rounded-control border border-border bg-amber-soft/60 px-4 py-2.5 text-[12.5px] text-fg-2"
    >
      <span className="flex min-w-0 items-center gap-2">
        <ShieldAlert aria-hidden="true" className="size-4 shrink-0 text-amber" />
        <span>
          Defined by project <code className="font-mono text-fg">{project}</code>. Edit its flake contract and sync the
          project instead.
        </span>
      </span>
      <Button variant="ghost" size="sm" className="border border-border" asChild>
        <Link to="/projects/$name" params={{ name: project }}>
          Open project
        </Link>
      </Button>
    </div>
  );
}
