import { Link } from "@tanstack/react-router";
import { useMemo, useState } from "react";
import { ArrowSquareOut, ArrowsClockwise, CircleNotch, Key, PencilSimple, Stack, X } from "@phosphor-icons/react";

import { useGroupApps, useRetry } from "../api/hooks";
import type { AppRow } from "../api/client";

import { StatusDot } from "@/components/status-dot";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { useToast } from "@/components/ui/toast";
import { errorMessage } from "@/lib/errors";

const DEPLOYMENT_RE = /^[a-z][a-z0-9-]{1,30}[a-z0-9]$/;

function UngroupedRow({
  app,
  checked,
  canOperate,
  onToggle,
}: {
  app: AppRow;
  checked: boolean;
  canOperate: boolean;
  onToggle: (checked: boolean) => void;
}) {
  const retry = useRetry();
  const toast = useToast();

  const wantsRetry = app.lifecycle === "failed" || app.lifecycle === "unconfigured";

  return (
    <li
      className={`min-w-0 px-3 py-3 transition-colors duration-120 ease-quiet sm:px-4 ${
        checked ? "bg-surface-2/50" : "hover:bg-surface-2/50"
      }`}
    >
      <div className="grid min-w-0 grid-cols-[minmax(0,1.4fr)_minmax(6.5rem,auto)_minmax(0,1fr)_auto] items-center gap-x-4 gap-y-2 [@media(max-width:820px)]:grid-cols-[minmax(0,1fr)_auto] [@media(max-width:820px)]:gap-x-3">
        {/* App identity and selection */}
        <div className="flex min-w-0 items-start gap-2.5">
          {canOperate ? (
            <div className="shrink-0 pt-0.5">
              <Checkbox
                aria-label={`Select ${app.name}`}
                checked={checked}
                onCheckedChange={(value) => onToggle(value === true)}
              />
            </div>
          ) : null}

          <div className="min-w-0">
            <div className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1">
              <Link
                className="min-w-0 max-w-full truncate font-mono text-[13px] font-medium text-fg no-underline hover:underline"
                to="/apps/$name"
                params={{ name: app.name }}
              >
                {app.name}
              </Link>

              <span className="shrink-0 rounded-control border border-border bg-surface-2/50 px-1.5 py-px font-mono text-[11px] text-muted">
                {app.kind}
              </span>

              {app.port ? (
                <span className="shrink-0 font-mono text-[11px] tabular-nums text-faint">:{app.port}</span>
              ) : null}
            </div>

            {app.detail ? <p className="m-0 mt-0.5 truncate text-[12px] text-muted">{app.detail}</p> : null}
          </div>
        </div>

        {/* Status */}
        <div className="min-w-0 [@media(max-width:820px)]:justify-self-end">
          <StatusDot lifecycle={app.lifecycle} />
        </div>

        {/* Route */}
        <div className="min-w-0 [@media(max-width:820px)]:col-start-1 [@media(max-width:820px)]:pl-7">
          {app.routed && app.url ? (
            <a
              className="inline-flex max-w-full min-w-0 items-center gap-1 font-mono text-[12px] text-fg-2 no-underline transition-colors duration-120 ease-quiet hover:text-fg hover:underline"
              href={app.url}
              target="_blank"
              rel="noreferrer"
            >
              <span className="truncate">{app.url.replace(/^https?:\/\//, "")}</span>

              <ArrowSquareOut className="size-3 shrink-0 text-faint" aria-hidden="true" />
            </a>
          ) : app.kind === "web" ? (
            <span className="font-mono text-[12px] text-faint">Not routed</span>
          ) : (
            <span className="font-mono text-[12px] text-faint">Internal</span>
          )}
        </div>

        {/* Actions */}
        {canOperate ? (
          <div className="flex min-w-0 flex-wrap items-center justify-end gap-1 [@media(max-width:820px)]:col-start-2 [@media(max-width:820px)]:row-start-2">
            {wantsRetry ? (
              <Button
                type="button"
                size="sm"
                className="h-7 gap-1 px-2"
                disabled={retry.isPending}
                onClick={() =>
                  retry.mutate(app.name, {
                    onSuccess: () => toast.success(`Retried ${app.name}.`),
                    onError: (error) => toast.error(errorMessage(error, `Could not retry ${app.name}.`)),
                  })
                }
              >
                {retry.isPending ? (
                  <CircleNotch aria-hidden="true" className="size-3.5 motion-safe:animate-spin" />
                ) : (
                  <ArrowsClockwise aria-hidden="true" className="size-3.5" />
                )}
                Retry
              </Button>
            ) : null}

            <Button variant="ghost" size="sm" className="h-7 gap-1 px-2 text-[12px] text-muted hover:text-fg" asChild>
              <Link to="/apps/$name/edit" params={{ name: app.name }}>
                <PencilSimple aria-hidden="true" className="size-3.5" />
                Edit
              </Link>
            </Button>

            <Button variant="ghost" size="sm" className="h-7 gap-1 px-2 text-[12px] text-muted hover:text-fg" asChild>
              <Link to="/apps/$name/env" params={{ name: app.name }}>
                <Key aria-hidden="true" className="size-3.5" />
                Secrets
              </Link>
            </Button>
          </div>
        ) : null}
      </div>
    </li>
  );
}

export function GroupForm({
  apps,
  canOperate,
  onGrouped,
}: {
  apps: AppRow[];
  canOperate: boolean;
  onGrouped: (message: string) => void;
}) {
  const group = useGroupApps();
  const toast = useToast();

  const [selected, setSelected] = useState<string[]>([]);
  const [deployment, setDeployment] = useState("");

  const visibleNames = useMemo(() => new Set(apps.map((app) => app.name)), [apps]);

  const activeSelected = useMemo(() => selected.filter((name) => visibleNames.has(name)), [selected, visibleNames]);

  const allSelected = apps.length > 0 && activeSelected.length === apps.length;

  const validName = DEPLOYMENT_RE.test(deployment);
  const ready = activeSelected.length > 0 && validName;

  const toggleApp = (name: string, checked: boolean) => {
    setSelected((current) =>
      checked ? (current.includes(name) ? current : [...current, name]) : current.filter((item) => item !== name),
    );
  };

  const toggleAll = (checked: boolean) => {
    if (checked) {
      setSelected(apps.map((app) => app.name));
    } else {
      setSelected((current) => current.filter((name) => !visibleNames.has(name)));
    }
  };

  return (
    <form
      className="min-w-0 overflow-hidden rounded-card border border-border bg-surface"
      onSubmit={(event) => {
        event.preventDefault();

        if (!ready) return;

        group.mutate(
          {
            deployment,
            apps: activeSelected,
          },
          {
            onSuccess: (result) => {
              const noun = result.moved === 1 ? "app" : "apps";

              onGrouped(`Grouped ${result.moved} ${noun} into ${result.deployment}.`);

              setSelected([]);
              setDeployment("");
            },
            onError: (error) => toast.error(errorMessage(error, "Could not group the selected apps.")),
          },
        );
      }}
    >
      {/* Selection toolbar */}
      {canOperate ? (
        <div className="flex min-w-0 flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2/50 px-3 py-2.5 sm:px-4">
          <label className="flex min-w-0 cursor-pointer select-none items-center gap-2.5 text-[12px] text-muted">
            <Checkbox
              aria-label="Select all ungrouped apps"
              checked={allSelected}
              onCheckedChange={(value) => toggleAll(value === true)}
            />

            <span className="min-w-0 truncate font-medium text-fg-2">
              {activeSelected.length > 0
                ? `${activeSelected.length} of ${apps.length} selected`
                : "Select apps to group"}
            </span>
          </label>

          {activeSelected.length > 0 ? (
            <Button
              type="button"
              variant="ghost"
              size="sm"
              className="h-7 shrink-0 gap-1 px-2 text-[12px] text-muted hover:text-fg"
              onClick={() => setSelected([])}
            >
              <X className="size-3" aria-hidden="true" />
              Clear
            </Button>
          ) : null}
        </div>
      ) : null}

      {/* Ungrouped app rows */}
      <ul className="m-0 list-none divide-y divide-border p-0">
        {apps.map((app) => (
          <UngroupedRow
            key={app.name}
            app={app}
            checked={activeSelected.includes(app.name)}
            canOperate={canOperate}
            onToggle={(checked) => toggleApp(app.name, checked)}
          />
        ))}
      </ul>

      {/* Grouping controls */}
      {canOperate ? (
        <div className="flex min-w-0 flex-col gap-2.5 border-t border-border bg-surface-2/30 px-3 py-3 sm:px-4">
          <div className="flex min-w-0 flex-col gap-2 sm:flex-row sm:flex-wrap sm:items-center">
            <Label htmlFor="group-name" className="shrink-0 text-[12px] font-medium text-muted">
              Group into
            </Label>

            <Input
              id="group-name"
              name="deployment"
              list="deployment-names"
              placeholder="deployment-name"
              value={deployment}
              onChange={(event) => setDeployment(event.target.value.trim().toLowerCase())}
              className="h-9 w-full min-w-0 bg-bg font-mono text-[13px] sm:max-w-[16rem]"
            />

            <Button
              type="submit"
              variant="primary"
              size="sm"
              className="h-9 w-full gap-1.5 sm:w-auto"
              disabled={!ready || group.isPending}
            >
              {group.isPending ? (
                <CircleNotch aria-hidden="true" className="size-3.5 motion-safe:animate-spin" />
              ) : (
                <Stack aria-hidden="true" className="size-3.5" />
              )}

              {activeSelected.length > 0 ? `Group ${activeSelected.length} selected` : "Group selected"}
            </Button>
          </div>

          <p className="m-0 text-[12px] leading-relaxed text-muted">
            {deployment.length > 0 && !validName
              ? "Use 3–32 lowercase letters, numbers, or hyphens, starting with a letter."
              : "Pick an existing deployment or enter a new name. Grouped apps move into that deployment."}
          </p>
        </div>
      ) : null}
    </form>
  );
}
