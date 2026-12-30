import { Link } from "@tanstack/react-router";
import {
  ArrowSquareOut,
  ArrowsClockwise,
  CircleNotch,
  Globe,
  Key,
  PencilSimple,
} from "@phosphor-icons/react";

import type { AppRow } from "@/api/client";
import { useRetry } from "@/api/hooks";
import { useSetRoute } from "@/api/project-hooks";
import { StatusDot } from "@/components/status-dot";
import { Button } from "@/components/ui/button";
import { useToast } from "@/components/ui/toast";
import { errorMessage } from "@/lib/errors";
import { isAttention } from "./filters";

export function MemberRow({ app, canOperate }: { app: AppRow; canOperate: boolean }) {
  const retry = useRetry();
  const enableRoute = useSetRoute();
  const toast = useToast();
  const wantsRetry = isAttention(app.lifecycle);

  return (
    <li className="min-w-0 px-4 py-3 transition-colors duration-150 ease-quiet hover:bg-surface-2/50">
      <div className="grid min-w-0 grid-cols-[minmax(0,1.5fr)_minmax(7rem,0.7fr)_minmax(0,1fr)_auto] items-center gap-x-4 gap-y-2 [@media(max-width:820px)]:grid-cols-[minmax(0,1fr)_auto] [@media(max-width:820px)]:gap-x-3">
        <div className="min-w-0">
          <div className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1">
            <Link
              className="min-w-0 max-w-full truncate font-mono text-[13px] font-medium text-fg no-underline hover:underline"
              to="/apps/$name"
              params={{ name: app.name }}
            >
              {app.name}
            </Link>

            <span className="shrink-0 rounded-code border border-border bg-surface-2 px-1.5 py-px font-mono text-[11px] text-muted">
              {app.kind}
            </span>

            {app.port ? (
              <span className="shrink-0 font-mono text-[11px] tabular-nums text-faint">:{app.port}</span>
            ) : null}
            {app.memory_mib != null && app.mem_limit_mib ? (
              <span
                title="Live container memory usage / limit"
                className={`shrink-0 rounded-code border px-1.5 py-px font-mono text-[11px] tabular-nums ${
                  app.memory_mib / app.mem_limit_mib >= 0.8
                    ? "border-amber-border bg-amber-soft text-amber"
                    : "border-border bg-surface-2 text-muted"
                }`}
              >
                {app.memory_mib}/{app.mem_limit_mib} MiB
              </span>
            ) : null}
          </div>

          {app.detail ? <p className="m-0 mt-0.5 truncate text-[12px] text-muted">{app.detail}</p> : null}
        </div>

        <div className="min-w-0 [@media(max-width:820px)]:justify-self-end">
          <StatusDot lifecycle={app.lifecycle} />
        </div>

        <div className="min-w-0 [@media(max-width:820px)]:col-start-1">
          {app.routed && app.url ? (
            <a
              className="inline-flex max-w-full items-center gap-1 font-mono text-[12px] text-fg-2 no-underline hover:text-fg hover:underline"
              href={app.url}
              target="_blank"
              rel="noreferrer"
            >
              <span className="truncate">{app.url.replace(/^https?:\/\//, "")}</span>
              <ArrowSquareOut className="size-3 shrink-0 text-faint" aria-hidden="true" />
            </a>
          ) : app.kind === "web" && canOperate ? (
            <Button
              type="button"
              variant="ghost"
              size="sm"
              className="h-6 px-1.5 font-mono text-[12px]"
              disabled={enableRoute.isPending}
              title="Assign the default domain route so nginx forwards public traffic to this app."
              onClick={() =>
                enableRoute.mutate(
                  { name: app.name },
                  {
                    onSuccess: () => toast.success(`Enabled the default route for ${app.name}.`),
                    onError: (error) => toast.error(errorMessage(error, `Could not route ${app.name}.`)),
                  },
                )
              }
            >
              {enableRoute.isPending ? (
                <CircleNotch className="size-3 motion-safe:animate-spin" aria-hidden="true" />
              ) : (
                <Globe className="size-3" aria-hidden="true" />
              )}
              <span>Enable route</span>
            </Button>
          ) : app.kind === "web" ? (
            <span className="font-mono text-[12px] text-faint">Not routed</span>
          ) : (
            <span className="font-mono text-[12px] text-faint">Internal</span>
          )}
        </div>

        {canOperate ? (
          <div className="flex min-w-0 flex-wrap items-center justify-end gap-1 [@media(max-width:820px)]:col-start-2 [@media(max-width:820px)]:row-start-2">
            {wantsRetry ? (
              <Button
                type="button"
                variant="default"
                size="sm"
                disabled={retry.isPending}
                onClick={() =>
                  retry.mutate(app.name, {
                    onSuccess: () => toast.success(`Retried ${app.name}.`),
                    onError: (error) => toast.error(errorMessage(error, `Could not retry ${app.name}.`)),
                  })
                }
              >
                {retry.isPending ? (
                  <CircleNotch className="size-3.5 motion-safe:animate-spin" aria-hidden="true" />
                ) : (
                  <ArrowsClockwise className="size-3.5" aria-hidden="true" />
                )}
                Retry
              </Button>
            ) : null}

            {app.project ? null : (
              <Button variant="ghost" size="sm" asChild>
                <Link to="/apps/$name/edit" params={{ name: app.name }}>
                  <PencilSimple className="size-3.5" aria-hidden="true" />
                  Edit
                </Link>
              </Button>
            )}

            <Button variant="ghost" size="sm" asChild>
              <Link to="/apps/$name/env" params={{ name: app.name }}>
                <Key className="size-3.5" aria-hidden="true" />
                Secrets
              </Link>
            </Button>
          </div>
        ) : null}
      </div>
    </li>
  );
}
