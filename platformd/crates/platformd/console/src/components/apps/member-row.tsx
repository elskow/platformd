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
import { Checkbox } from "@/components/ui/checkbox";
import { useToast } from "@/components/ui/toast";
import { errorMessage } from "@/lib/errors";
import { isAttention } from "./filters";

export function MemberRow({
  app,
  canOperate,
  selectable = false,
  checked = false,
  onToggle,
}: {
  app: AppRow;
  canOperate: boolean;
  selectable?: boolean;
  checked?: boolean;
  onToggle?: (checked: boolean) => void;
}) {
  const retry = useRetry();
  const enableRoute = useSetRoute();
  const toast = useToast();
  const wantsRetry = isAttention(app.lifecycle);
  const showDetail = Boolean(app.detail) && (wantsRetry || app.lifecycle === "waking");
  const memHigh =
    app.memory_mib != null &&
    app.mem_limit_mib != null &&
    app.mem_limit_mib > 0 &&
    app.memory_mib / app.mem_limit_mib >= 0.8;

  return (
    <li
      className={`min-w-0 px-3.5 py-2.5 transition-colors duration-150 ease-quiet sm:px-4 ${
        checked ? "bg-surface-2/50" : "hover:bg-surface-2/40"
      }`}
    >
      <div
        className={`grid min-w-0 items-center gap-x-4 gap-y-1.5 [@media(max-width:820px)]:grid-cols-[minmax(0,1fr)_auto] [@media(max-width:820px)]:gap-x-3 [@media(max-width:820px)]:gap-y-1 ${
          canOperate
            ? "grid-cols-[minmax(0,1.4fr)_6.5rem_minmax(0,1fr)_6.5rem_11.5rem]"
            : "grid-cols-[minmax(0,1.4fr)_6.5rem_minmax(0,1fr)_6.5rem]"
        }`}
      >
        <div className={selectable ? "flex min-w-0 items-center gap-1.5" : "min-w-0"}>
          {selectable ? (
            <label className="-ml-1.5 inline-grid size-7 shrink-0 cursor-pointer place-items-center rounded-code [@media(max-width:820px)]:size-11">
              <Checkbox
                aria-label={`Select ${app.name}`}
                checked={checked}
                onCheckedChange={(value) => onToggle?.(value === true)}
                className="shrink-0"
              />
            </label>
          ) : null}

          <div className="min-w-0">
            <div className="flex min-w-0 flex-wrap items-baseline gap-x-2 gap-y-0.5">
              <Link
                className="min-w-0 max-w-full truncate font-mono text-[13px] font-medium text-fg no-underline hover:underline"
                to="/apps/$name"
                params={{ name: app.name }}
              >
                {app.name}
              </Link>

              <span className="shrink-0 font-mono text-[12px] tabular-nums text-faint">
                {app.kind}
                {app.port ? ` · :${app.port}` : ""}
                {app.kind === "web" && app.always_on ? " · always on" : ""}
              </span>
            </div>

            {showDetail ? (
              <p className="m-0 mt-0.5 truncate text-[12px] text-muted">{app.detail}</p>
            ) : null}
          </div>
        </div>

        <div className="min-w-0 [@media(max-width:820px)]:justify-self-end" title={app.detail || undefined}>
          <StatusDot lifecycle={app.lifecycle} />
        </div>

        <div
          className={`min-w-0 ${
            app.kind === "web"
              ? "[@media(max-width:820px)]:col-start-1 [@media(max-width:820px)]:row-start-2"
              : "[@media(max-width:820px)]:hidden"
          }`}
        >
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
          ) : null}
        </div>

        <div
          className={`min-w-0 whitespace-nowrap text-right ${
            app.kind === "web"
              ? "[@media(max-width:820px)]:hidden"
              : "[@media(max-width:820px)]:col-start-1 [@media(max-width:820px)]:row-start-2 [@media(max-width:820px)]:text-left"
          }`}
        >
          {app.memory_mib != null && app.mem_limit_mib ? (
            <span
              title="Live container memory usage / limit"
              className={`font-mono text-[12px] tabular-nums ${
                memHigh ? "font-medium text-amber" : "text-muted"
              }`}
            >
              {app.memory_mib}/{app.mem_limit_mib} MiB
            </span>
          ) : app.mem_limit_mib ? (
            <span
              title="Configured memory limit"
              className="font-mono text-[12px] tabular-nums text-faint"
            >
              {app.mem_limit_mib} MiB
            </span>
          ) : null}
        </div>

        {canOperate ? (
          <div
            className={`flex min-w-0 items-center justify-end gap-1 [@media(max-width:820px)]:col-start-2 [@media(max-width:820px)]:row-start-2 ${
              wantsRetry ? "flex-wrap" : "flex-nowrap"
            }`}
          >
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
