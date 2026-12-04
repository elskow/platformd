import { Link } from "@tanstack/react-router";
import { ExternalLink, KeyRound, LoaderCircle, Pencil, RotateCw } from "lucide-react";

import { ApiError } from "@/api/client";
import type { AppRow } from "@/api/client";
import { useRetry } from "@/api/hooks";
import { StatusDot } from "@/components/status-dot";
import { Button } from "@/components/ui/button";
import { isAttention } from "./filters";

export function MemberRow({ app, canOperate }: { app: AppRow; canOperate: boolean }) {
  const retry = useRetry();
  const wantsRetry = isAttention(app.lifecycle);
  const retryError = retry.error instanceof ApiError ? retry.error.message : null;

  return (
    <li className="px-4 py-3 transition-colors duration-120 ease-quiet hover:bg-surface-2/40">
      <div className="grid grid-cols-[minmax(0,1.4fr)_minmax(6.5rem,auto)_minmax(0,1fr)_auto] items-center gap-x-4 gap-y-2 [@media(max-width:820px)]:flex [@media(max-width:820px)]:flex-col [@media(max-width:820px)]:items-stretch">
        <div className="min-w-0">
          <div className="flex flex-wrap items-center gap-2">
            <Link
              className="truncate font-mono text-[13px] font-medium text-fg no-underline hover:underline"
              to="/apps/$name"
              params={{ name: app.name }}
            >
              {app.name}
            </Link>
            <span className="inline-flex items-center rounded-control border border-border bg-surface-2/60 px-1.5 py-px font-mono text-[10.5px] text-muted">
              {app.kind}
            </span>
            <span className="font-mono text-[11px] tabular-nums text-faint">:{app.port}</span>
          </div>
          {app.detail ? <p className="m-0 mt-0.5 truncate text-[11.5px] text-muted">{app.detail}</p> : null}
        </div>

        <div className="shrink-0">
          <StatusDot lifecycle={app.lifecycle} />
        </div>

        <div className="min-w-0">
          {app.url ? (
            <a
              className="inline-flex max-w-full items-center gap-1 font-mono text-[11.5px] text-fg-2 no-underline transition-colors duration-120 ease-quiet hover:text-fg hover:underline"
              href={app.url}
              target="_blank"
              rel="noreferrer"
            >
              <span className="truncate">{app.url.replace(/^https?:\/\//, "")}</span>
              <ExternalLink className="size-3 shrink-0 text-faint" aria-hidden="true" />
            </a>
          ) : (
            <span className="font-mono text-[11.5px] text-faint">No route</span>
          )}
        </div>

        {canOperate ? (
          <div className="flex items-center justify-end gap-1 [@media(max-width:820px)]:justify-start [@media(max-width:820px)]:border-t [@media(max-width:820px)]:border-border/60 [@media(max-width:820px)]:pt-2">
            {wantsRetry ? (
              <Button type="button" size="sm" disabled={retry.isPending} onClick={() => retry.mutate(app.name)}>
                {retry.isPending ? (
                  <LoaderCircle aria-hidden="true" className="size-3.5 motion-safe:animate-spin" />
                ) : (
                  <RotateCw aria-hidden="true" className="size-3.5" />
                )}
                Retry
              </Button>
            ) : null}
            <Button variant="ghost" size="sm" className="h-7 gap-1.5 px-2 text-[12px] text-muted hover:text-fg" asChild>
              <Link to="/apps/$name/edit" params={{ name: app.name }}>
                <Pencil aria-hidden="true" className="size-3.5" />
                Edit
              </Link>
            </Button>
            <Button variant="ghost" size="sm" className="h-7 gap-1.5 px-2 text-[12px] text-muted hover:text-fg" asChild>
              <Link to="/apps/$name/env" params={{ name: app.name }}>
                <KeyRound aria-hidden="true" className="size-3.5" />
                Secrets
              </Link>
            </Button>
          </div>
        ) : null}
      </div>

      {retryError ? (
        <p className="m-0 mt-2 text-[11.5px] text-red" role="alert">
          {retryError}
        </p>
      ) : null}
    </li>
  );
}
