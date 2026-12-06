import { Link } from "@tanstack/react-router";
import { ExternalLink, KeyRound, LoaderCircle, Pencil, RotateCw } from "lucide-react";

import { ApiError } from "@/api/client";
import type { AppRow } from "@/api/client";
import { useRetry } from "@/api/hooks";
import { StatusDot } from "@/components/status-dot";
import { Button } from "@/components/ui/button";
import { DefinedByProject, ProjectBadge } from "@/components/projects/project-badge";
import { isAttention } from "./filters";

export function MemberRow({ app, canOperate }: { app: AppRow; canOperate: boolean }) {
  const retry = useRetry();
  const wantsRetry = isAttention(app.lifecycle);
  const retryError = retry.error instanceof ApiError ? retry.error.message : null;

  return (
    <li className="min-w-0 px-3 py-3 transition-colors duration-120 ease-quiet hover:bg-surface-2/40 sm:px-4">
      <div className="grid min-w-0 grid-cols-[minmax(0,1.5fr)_minmax(7rem,0.7fr)_minmax(0,1fr)_auto] items-center gap-x-4 gap-y-2 [@media(max-width:820px)]:grid-cols-[minmax(0,1fr)_auto] [@media(max-width:820px)]:gap-x-3">
        {/* App identity */}
        <div className="min-w-0">
          <div className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1">
            <Link
              className="min-w-0 max-w-full truncate font-mono text-[13px] font-medium text-fg no-underline hover:underline"
              to="/apps/$name"
              params={{ name: app.name }}
            >
              {app.name}
            </Link>

            <span className="shrink-0 rounded-control border border-border bg-surface-2/60 px-1.5 py-px font-mono text-[11px] text-muted">
              {app.kind}
            </span>

            {app.project ? <ProjectBadge /> : null}

            <span className="shrink-0 font-mono text-[11px] tabular-nums text-faint">:{app.port}</span>
          </div>

          {app.detail ? <p className="m-0 mt-0.5 truncate text-[12px] text-muted">{app.detail}</p> : null}
        </div>

        {/* Status */}
        <div className="min-w-0 [@media(max-width:820px)]:justify-self-end">
          <StatusDot lifecycle={app.lifecycle} />
        </div>

        {/* Route */}
        <div className="min-w-0 [@media(max-width:820px)]:col-start-1">
          {app.url ? (
            <a
              className="inline-flex max-w-full items-center gap-1 font-mono text-[12px] text-fg-2 no-underline hover:text-fg hover:underline"
              href={app.url}
              target="_blank"
              rel="noreferrer"
            >
              <span className="truncate">{app.url.replace(/^https?:\/\//, "")}</span>
              <ExternalLink className="size-3 shrink-0 text-faint" aria-hidden="true" />
            </a>
          ) : (
            <span className="font-mono text-[12px] text-faint">No route</span>
          )}
        </div>

        {/* Actions */}
        {canOperate || app.project ? (
          <div className="flex min-w-0 flex-wrap items-center justify-end gap-1 [@media(max-width:820px)]:col-start-2 [@media(max-width:820px)]:row-start-2">
            {canOperate && wantsRetry ? (
              <Button
                type="button"
                size="sm"
                className="h-7 px-2"
                disabled={retry.isPending}
                onClick={() => retry.mutate(app.name)}
              >
                {retry.isPending ? (
                  <LoaderCircle className="size-3.5 motion-safe:animate-spin" />
                ) : (
                  <RotateCw className="size-3.5" />
                )}
                Retry
              </Button>
            ) : null}

            {app.project ? (
              <DefinedByProject
                project={app.project}
                className="px-1 text-[11.5px] leading-snug text-muted"
              />
            ) : (
              <Button variant="ghost" size="sm" className="h-7 gap-1 px-2 text-[12px] text-muted hover:text-fg" asChild>
                <Link to="/apps/$name/edit" params={{ name: app.name }}>
                  <Pencil className="size-3.5" aria-hidden="true" />
                  Edit
                </Link>
              </Button>
            )}

            {canOperate ? (
              <Button variant="ghost" size="sm" className="h-7 gap-1 px-2 text-[12px] text-muted hover:text-fg" asChild>
                <Link to="/apps/$name/env" params={{ name: app.name }}>
                  <KeyRound className="size-3.5" aria-hidden="true" />
                  Secrets
                </Link>
              </Button>
            ) : null}
          </div>
        ) : null}
      </div>

      {retryError ? (
        <p className="m-0 mt-2 text-[12px] text-red" role="alert">
          {retryError}
        </p>
      ) : null}
    </li>
  );
}
