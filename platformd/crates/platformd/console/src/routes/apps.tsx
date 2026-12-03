import { Link, useLocation } from "@tanstack/react-router";
import { useEffect, useMemo, useState } from "react";
import {
  Boxes,
  CheckCircle2,
  ExternalLink,
  KeyRound,
  Layers,
  LoaderCircle,
  Pencil,
  Play,
  Plus,
  RotateCw,
  Search,
  Square,
  TriangleAlert,
  X,
} from "lucide-react";

import { useApps, useDeploymentAction, useRetry, useSession } from "../api/hooks";
import type { AppRow, DeploymentCard } from "../api/client";
import { ApiError } from "../api/client";
import { StatusDot } from "@/components/status-dot";
import { EmptyState, PageActions, PageHead, PageSub } from "@/components/page";
import { Button } from "@/components/ui/button";
import { AppsSkeleton } from "@/components/skeletons";
import { GroupForm } from "./group-form";

type FilterState = "all" | "running" | "attention";

function isAttention(lifecycle: string) {
  return lifecycle === "failed" || lifecycle === "unconfigured";
}

function matchesApp(app: AppRow, query: string, filter: FilterState) {
  if (filter === "running" && app.lifecycle !== "running") return false;
  if (filter === "attention" && !isAttention(app.lifecycle)) return false;
  if (!query) return true;
  const hay = `${app.name} ${app.kind} ${app.port} ${app.url ?? ""} ${app.detail ?? ""}`.toLowerCase();
  return hay.includes(query);
}

function SectionHeader({ title, count }: { title: string; count?: number }) {
  return (
    <div className="mb-2.5 flex items-center gap-2">
      <h2 className="m-0 text-[13px] font-medium tracking-[-0.01em] text-fg">{title}</h2>
      {typeof count === "number" ? (
        <span className="inline-flex h-4.5 min-w-4.5 items-center justify-center rounded-full border border-border bg-surface-2 px-1.5 font-mono text-[10.5px] tabular-nums text-muted">
          {count}
        </span>
      ) : null}
    </div>
  );
}

function MemberRow({ app, canOperate }: { app: AppRow; canOperate: boolean }) {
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

function DeploymentSection({ card, canOperate }: { card: DeploymentCard; canOperate: boolean }) {
  const action = useDeploymentAction();
  const complete = card.running === card.total && card.total > 0;
  const anythingUp = card.running > 0;
  const failure = action.error instanceof ApiError ? action.error.message : null;
  const pendingAction = action.isPending ? action.variables?.action : null;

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
              title={complete ? "Every app in this deployment is already up." : undefined}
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

export function AppsPage() {
  const apps = useApps();
  const session = useSession();
  const location = useLocation();
  const canOperate = session.data?.can_operate ?? false;
  const [grouped, setGrouped] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<FilterState>("all");

  const known = useMemo(() => {
    const names = apps.data?.deployments.map((card) => card.name) ?? [];
    return [...new Set(names)].sort();
  }, [apps.data]);

  const counts = useMemo(() => {
    if (!apps.data) return { all: 0, running: 0, attention: 0 };
    const allApps = [...apps.data.deployments.flatMap((d) => d.members), ...apps.data.ungrouped];
    return {
      all: allApps.length,
      running: allApps.filter((a) => a.lifecycle === "running").length,
      attention: allApps.filter((a) => isAttention(a.lifecycle)).length,
    };
  }, [apps.data]);

  const { filteredDeployments, filteredUngrouped } = useMemo(() => {
    if (!apps.data) return { filteredDeployments: [], filteredUngrouped: [] };
    const q = query.trim().toLowerCase();

    const filteredDeployments = apps.data.deployments
      .map((card) => {
        const nameMatch = q !== "" && card.name.toLowerCase().includes(q);
        const members = card.members.filter((app) => matchesApp(app, nameMatch ? "" : q, filter));
        if (members.length === 0) return null;
        return { ...card, members };
      })
      .filter((card): card is DeploymentCard => card !== null);

    const filteredUngrouped = apps.data.ungrouped.filter((app) => matchesApp(app, q, filter));

    return { filteredDeployments, filteredUngrouped };
  }, [apps.data, query, filter]);

  useEffect(() => {
    if (location.hash) {
      document.getElementById(location.hash)?.scrollIntoView({ behavior: "smooth", block: "start" });
    }
  }, [location.hash]);

  if (apps.isPending) {
    return <AppsSkeleton />;
  }
  if (apps.isError) {
    const message = apps.error instanceof ApiError ? apps.error.message : "Could not load apps.";
    return (
      <EmptyState
        title={message}
        icon={<TriangleAlert aria-hidden="true" className="size-6" />}
        hint="The console could not reach the daemon."
        action={
          <Button type="button" onClick={() => void apps.refetch()}>
            <RotateCw aria-hidden="true" />
            Try again
          </Button>
        }
      />
    );
  }

  const view = apps.data;
  const isEmpty = view.deployments.length === 0 && view.ungrouped.length === 0;
  const isFiltering = query.trim() !== "" || filter !== "all";
  const noMatches = !isEmpty && filteredDeployments.length === 0 && filteredUngrouped.length === 0;

  const filters: { id: FilterState; label: string; count: number }[] = [
    { id: "all", label: "All", count: counts.all },
    { id: "running", label: "Running", count: counts.running },
    { id: "attention", label: "Attention", count: counts.attention },
  ];

  return (
    <div className="flex flex-col gap-6">
      <PageHead>
        <div>
          <h1>Apps</h1>
          <PageSub>Every deployment on this node. Open an app to inspect state and logs.</PageSub>
        </div>
        <PageActions>
          <Button variant="primary" asChild>
            <Link to="/deployments/new">
              <Plus aria-hidden="true" />
              New deployment
            </Link>
          </Button>
        </PageActions>
      </PageHead>

      {grouped ? (
        <div
          className="flex items-center justify-between gap-3 rounded-lg border border-border bg-bg px-3.5 py-2.5 text-[12.5px] text-fg-2"
          role="status"
        >
          <div className="flex items-center gap-2">
            <CheckCircle2 className="size-4 shrink-0 text-green" aria-hidden="true" />
            <span>{grouped}</span>
          </div>
          <Button
            type="button"
            variant="ghost"
            size="icon"
            className="size-6 text-muted hover:text-fg"
            aria-label="Dismiss notification"
            onClick={() => setGrouped(null)}
          >
            <X className="size-3.5" aria-hidden="true" />
          </Button>
        </div>
      ) : null}

      {!isEmpty ? (
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="relative min-w-55 flex-1">
            <Search
              className="pointer-events-none absolute left-3 top-1/2 size-3.5 -translate-y-1/2 text-faint"
              aria-hidden="true"
            />
            <input
              type="search"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Filter deployments, apps, or routes..."
              aria-label="Filter deployments, apps, or routes"
              className="h-8 w-full rounded-control border border-border bg-bg pl-8 pr-8 text-[12.5px] text-fg placeholder:text-faint transition-colors duration-120 ease-quiet focus:border-fg-2/40 focus:outline-none"
            />
            {query ? (
              <button
                type="button"
                onClick={() => setQuery("")}
                aria-label="Clear filter"
                className="absolute right-2 top-1/2 grid size-5 -translate-y-1/2 place-items-center rounded text-faint hover:text-fg"
              >
                <X className="size-3.5" aria-hidden="true" />
              </button>
            ) : null}
          </div>

          <div
            role="group"
            aria-label="Filter by state"
            className="inline-flex items-center rounded-control border border-border bg-bg p-0.5"
          >
            {filters.map((item) => {
              const active = filter === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => setFilter(item.id)}
                  className={`inline-flex h-7 items-center gap-1.5 rounded-[calc(var(--radius-control)-2px)] px-2.5 text-[12px] font-medium transition-colors duration-120 ease-quiet ${
                    active ? "bg-surface-2 text-fg" : "text-muted hover:text-fg"
                  }`}
                >
                  <span>{item.label}</span>
                  <span className="font-mono text-[10.5px] tabular-nums text-faint">{item.count}</span>
                </button>
              );
            })}
          </div>
        </div>
      ) : null}

      {isEmpty ? (
        <EmptyState
          title="No apps yet"
          icon={<Boxes aria-hidden="true" className="size-6" />}
          hint="Create a deployment to run your first app."
          action={
            <Button variant="primary" asChild>
              <Link to="/deployments/new">
                <Plus aria-hidden="true" />
                New deployment
              </Link>
            </Button>
          }
        />
      ) : null}

      {noMatches ? (
        <div className="flex flex-col items-center justify-center rounded-lg border border-dashed border-border bg-bg px-6 py-12 text-center">
          <p className="m-0 text-[13px] font-medium text-fg">No matching apps</p>
          <p className="m-0 mt-1 text-[12px] text-muted">Try adjusting your search query or state filter.</p>
          {isFiltering ? (
            <Button
              type="button"
              variant="ghost"
              size="sm"
              className="mt-3 border border-border"
              onClick={() => {
                setQuery("");
                setFilter("all");
              }}
            >
              Clear filters
            </Button>
          ) : null}
        </div>
      ) : null}

      {filteredDeployments.length > 0 ? (
        <section>
          <SectionHeader title="Deployments" count={filteredDeployments.length} />
          <div className="flex flex-col gap-3">
            {filteredDeployments.map((card) => (
              <DeploymentSection key={card.name} card={card} canOperate={canOperate} />
            ))}
          </div>
        </section>
      ) : null}

      {filteredUngrouped.length > 0 ? (
        <section>
          <SectionHeader title="Ungrouped" count={filteredUngrouped.length} />
          <GroupForm apps={filteredUngrouped} canOperate={canOperate} onGrouped={setGrouped} />
          {known.length > 0 ? (
            <datalist id="deployment-names">
              {known.map((name) => (
                <option key={name} value={name} />
              ))}
            </datalist>
          ) : null}
        </section>
      ) : null}
    </div>
  );
}
