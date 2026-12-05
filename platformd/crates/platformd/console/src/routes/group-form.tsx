import { Link } from "@tanstack/react-router";
import { useMemo, useState } from "react";
import { ExternalLink, Group, KeyRound, LoaderCircle, Pencil, RotateCw, X } from "lucide-react";

import { useGroupApps, useRetry } from "../api/hooks";
import type { AppRow } from "../api/client";
import { ApiError } from "../api/client";
import { StatusDot } from "@/components/status-dot";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";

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
  const wantsRetry = app.lifecycle === "failed" || app.lifecycle === "unconfigured";
  const retryError = retry.error instanceof ApiError ? retry.error.message : null;

  return (
    <li
      className={`px-4 py-3 transition-colors duration-120 ease-quiet ${
        checked ? "bg-surface-2/50" : "hover:bg-surface-2/40"
      }`}
    >
      <div className="grid grid-cols-[minmax(0,1.4fr)_minmax(6.5rem,auto)_minmax(0,1fr)_auto] items-center gap-x-4 gap-y-2 [@media(max-width:820px)]:flex [@media(max-width:820px)]:flex-col [@media(max-width:820px)]:items-stretch">
        <div className="flex min-w-0 items-start gap-3">
          {canOperate ? (
            <div className="pt-0.5">
              <Checkbox
                aria-label={`Select ${app.name}`}
                checked={checked}
                onCheckedChange={(value) => onToggle(value === true)}
              />
            </div>
          ) : null}
          <div className="min-w-0">
            <div className="flex flex-wrap items-center gap-2">
              <Link
                className="truncate font-mono text-[13px] font-medium text-fg no-underline hover:underline"
                to="/apps/$name"
                params={{ name: app.name }}
              >
                {app.name}
              </Link>
              <span className="inline-flex items-center rounded-control border border-border bg-surface-2/60 px-1.5 py-px font-mono text-[11px] text-muted">
                {app.kind}
              </span>
              <span className="font-mono text-[11.5px] tabular-nums text-faint">:{app.port}</span>
            </div>
            {app.detail ? <p className="m-0 mt-0.5 truncate text-[12px] text-muted">{app.detail}</p> : null}
          </div>
        </div>

        <div className={`shrink-0 ${canOperate ? "[@media(max-width:820px)]:pl-7" : ""}`}>
          <StatusDot lifecycle={app.lifecycle} />
        </div>

        <div className={`min-w-0 ${canOperate ? "[@media(max-width:820px)]:pl-7" : ""}`}>
          {app.url ? (
            <a
              className="inline-flex max-w-full items-center gap-1 font-mono text-[12px] text-fg-2 no-underline transition-colors duration-120 ease-quiet hover:text-fg hover:underline"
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
        <p className="m-0 mt-2 pl-7 text-[11.5px] text-red" role="alert">
          {retryError}
        </p>
      ) : null}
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
  const [selected, setSelected] = useState<string[]>([]);
  const [deployment, setDeployment] = useState("");

  const visibleNames = useMemo(() => new Set(apps.map((app) => app.name)), [apps]);
  const activeSelected = useMemo(() => selected.filter((name) => visibleNames.has(name)), [selected, visibleNames]);
  const allSelected = apps.length > 0 && activeSelected.length === apps.length;
  const validName = DEPLOYMENT_RE.test(deployment);
  const ready = activeSelected.length > 0 && validName;
  const failure = group.error instanceof ApiError ? group.error.message : null;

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
      className="overflow-hidden rounded-lg border border-border bg-bg"
      onSubmit={(event) => {
        event.preventDefault();
        if (!ready) return;
        group.mutate(
          { deployment, apps: activeSelected },
          {
            onSuccess: (result) => {
              const noun = result.moved === 1 ? "app" : "apps";
              onGrouped(`Grouped ${result.moved} ${noun} into ${result.deployment}.`);
              setSelected([]);
              setDeployment("");
            },
          },
        );
      }}
    >
      {canOperate ? (
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2/40 px-4 py-2.5">
          <label className="flex cursor-pointer items-center gap-2.5 text-[12px] text-muted select-none">
            <Checkbox
              aria-label="Select all ungrouped apps"
              checked={allSelected}
              onCheckedChange={(value) => toggleAll(value === true)}
            />
            <span className="font-medium text-fg-2">
              {activeSelected.length > 0 ? `${activeSelected.length} of ${apps.length} selected` : "Select apps to group"}
            </span>
          </label>
          {activeSelected.length > 0 ? (
            <Button
              type="button"
              variant="ghost"
              size="sm"
              className="h-7 gap-1 px-2 text-[12px] text-muted hover:text-fg"
              onClick={() => setSelected([])}
            >
              <X className="size-3" aria-hidden="true" />
              Clear
            </Button>
          ) : null}
        </div>
      ) : null}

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

      {canOperate ? (
        <div className="flex flex-col gap-2 border-t border-border bg-surface-2/30 px-4 py-3">
          <div className="flex flex-wrap items-center gap-2">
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
              className="h-8 min-w-44 max-w-[16rem] flex-1 bg-bg font-mono text-[12.5px]"
            />
            <Button
              type="submit"
              variant="primary"
              size="sm"
              className="h-8 gap-1.5"
              disabled={!ready || group.isPending}
            >
              {group.isPending ? (
                <LoaderCircle aria-hidden="true" className="size-3.5 motion-safe:animate-spin" />
              ) : (
                <Group aria-hidden="true" className="size-3.5" />
              )}
              {activeSelected.length > 0 ? `Group ${activeSelected.length} selected` : "Group selected"}
            </Button>
          </div>

          <p className="m-0 text-[12px] text-muted">
            {deployment.length > 0 && !validName
              ? "Use 3–32 lowercase letters, numbers, or hyphens, starting with a letter."
              : "Pick an existing deployment or enter a new name. Grouped apps move into that deployment."}
          </p>

          {failure ? (
            <p className="m-0 text-[12px] text-red" role="alert">
              {failure}
            </p>
          ) : null}
        </div>
      ) : null}
    </form>
  );
}
