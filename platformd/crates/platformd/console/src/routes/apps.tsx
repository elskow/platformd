import { Link, useLocation } from "@tanstack/react-router";
import { useEffect, useMemo, useState } from "react";
import { Boxes, GitBranch, LoaderCircle, Plus, RefreshCw, RotateCw, Search, TriangleAlert, X } from "lucide-react";

import { useApps, useReconcile, useSession } from "../api/hooks";
import type { DeploymentCard } from "../api/client";
import { ApiError } from "../api/client";

import { DeploymentSection } from "@/components/apps/deployment-section";
import { isAttention, matchesApp, type FilterState } from "@/components/apps/filters";
import { SectionHeader } from "@/components/apps/section-header";
import { Notice } from "@/components/notice";
import { EmptyState, PageActions, PageHead, PageSub } from "@/components/page";
import { Button } from "@/components/ui/button";
import { AppsSkeleton } from "@/components/skeletons";

import { GroupForm } from "./group-form";

type SourceFilter = "all" | "local" | "project";

const FILTERS: { id: FilterState; label: string }[] = [
  { id: "all", label: "All apps" },
  { id: "running", label: "Running" },
  { id: "attention", label: "Needs attention" },
];

export function AppsPage() {
  const apps = useApps();
  const session = useSession();
  const reconcile = useReconcile();
  const location = useLocation();

  const canOperate = session.data?.can_operate ?? false;
  const [notice, setNotice] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<FilterState>("all");
  const [sourceFilter, setSourceFilter] = useState<SourceFilter>("all");

  const known = useMemo(() => {
    const names = apps.data?.deployments.map((deployment) => deployment.name) ?? [];
    return [...new Set(names)].sort();
  }, [apps.data]);

  const counts = useMemo(() => {
    if (!apps.data) return { all: 0, running: 0, attention: 0 };
    const allApps = [...apps.data.deployments.flatMap((deployment) => deployment.members), ...apps.data.ungrouped];
    return {
      all: allApps.length,
      running: allApps.filter((app) => app.lifecycle === "running").length,
      attention: allApps.filter((app) => isAttention(app.lifecycle)).length,
    };
  }, [apps.data]);

  const hasLocalDeployments = useMemo(
    () => (apps.data?.deployments.some((d) => !d.project) ?? false) || (apps.data?.ungrouped.length ?? 0) > 0,
    [apps.data],
  );
  const hasProjects = useMemo(() => apps.data?.deployments.some((d) => Boolean(d.project)) ?? false, [apps.data]);
  const showSourceFilter = hasLocalDeployments && hasProjects;

  const { filteredDeployments, filteredUngrouped } = useMemo(() => {
    if (!apps.data) return { filteredDeployments: [], filteredUngrouped: [] };
    const search = query.trim().toLowerCase();

    const filteredDeployments = apps.data.deployments
      .map((deployment) => {
        const isProject = Boolean(deployment.project);
        if (sourceFilter === "local" && isProject) return null;
        if (sourceFilter === "project" && !isProject) return null;

        const metaHay = `${deployment.name} ${deployment.project?.repo ?? ""} ${deployment.project?.branch ?? ""}`.toLowerCase();
        const cardMatches = search !== "" && metaHay.includes(search);
        const members = deployment.members.filter((app) => matchesApp(app, cardMatches ? "" : search, filter));

        const projectNeedsAttention =
          deployment.project?.state === "error" || deployment.project?.state === "stale";
        if (deployment.members.length === 0 && isProject) {
          const statusOk =
            filter === "all" || (filter === "attention" && projectNeedsAttention);
          if (!statusOk) return null;
          if (search !== "" && !cardMatches) return null;
          return deployment;
        }
        if (members.length === 0) return null;
        return { ...deployment, members };
      })
      .filter((deployment): deployment is DeploymentCard => deployment !== null);

    const filteredUngrouped =
      sourceFilter === "project" ? [] : apps.data.ungrouped.filter((app) => matchesApp(app, search, filter));

    return { filteredDeployments, filteredUngrouped };
  }, [apps.data, query, filter, sourceFilter]);

  const targetHashId = location.hash ? decodeURIComponent(location.hash.slice(1)) : null;

  useEffect(() => {
    if (!targetHashId) return;
    document.getElementById(targetHashId)?.scrollIntoView({ behavior: "smooth", block: "start" });
  }, [targetHashId]);

  if (apps.isPending) return <AppsSkeleton />;

  if (apps.isError) {
    const message = apps.error instanceof ApiError ? apps.error.message : "Could not load apps.";
    return (
      <EmptyState
        title={message}
        icon={<TriangleAlert aria-hidden="true" className="size-6" />}
        hint="The console could not reach the server."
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
  const isFiltering = query.trim() !== "" || filter !== "all" || sourceFilter !== "all";
  const noMatches = !isEmpty && filteredDeployments.length === 0 && filteredUngrouped.length === 0;
  const hasResults = !isEmpty && !noMatches;
  const autoExpandAll = isFiltering || filteredDeployments.length <= 4;

  return (
    <div className="flex min-w-0 w-full flex-col gap-5 sm:gap-6">
      <PageHead>
        <div className="flex min-w-0 w-full flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
          <div className="min-w-0">
            <h1>Apps</h1>
            <PageSub>Manage container deployments, connected GitHub Nix repositories, routes, and secrets.</PageSub>
          </div>

          {canOperate ? (
            <PageActions>
              <Button
                type="button"
                variant="default"
                className="w-full sm:w-auto"
                disabled={reconcile.isPending}
                onClick={() => {
                  setNotice(null);
                  reconcile.mutate(undefined, {
                    onSuccess: () => setNotice("All apps have been synced with their configuration."),
                  });
                }}
              >
                {reconcile.isPending ? (
                  <LoaderCircle aria-hidden="true" className="motion-safe:animate-spin" />
                ) : (
                  <RefreshCw aria-hidden="true" />
                )}
                {reconcile.isPending ? "Syncing…" : "Sync now"}
              </Button>

              <Button variant="default" className="w-full sm:w-auto" asChild>
                <Link to="/projects/new">
                  <GitBranch aria-hidden="true" />
                  Connect repo
                </Link>
              </Button>

              <Button variant="primary" className="w-full sm:w-auto" asChild>
                <Link to="/deployments/new">
                  <Plus aria-hidden="true" />
                  New deployment
                </Link>
              </Button>
            </PageActions>
          ) : null}
        </div>
      </PageHead>

      {notice ? (
        <Notice tone="notice" onDismiss={() => setNotice(null)}>
          {notice}
        </Notice>
      ) : null}

      {reconcile.isError ? (
        <Notice tone="error" onDismiss={() => reconcile.reset()}>
          {reconcile.error instanceof ApiError ? reconcile.error.message : "Could not sync apps. Please try again."}
        </Notice>
      ) : null}

      {hasProjects && view.local_headroom && view.limits ? (
        <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1 rounded-control border border-border bg-surface px-4 py-2 text-[12px] text-muted">
          <span className="inline-flex items-center gap-2">
            <span>Remaining for container deployments</span>
            <span className="font-mono tabular-nums text-fg-2">
              {view.local_headroom.mib} MiB · {view.local_headroom.apps} apps
            </span>
          </span>
          <span className="text-faint">
            Fleet limit {view.limits.budget_mib} MiB · {view.limits.max_apps} apps
          </span>
        </div>
      ) : null}

      {!isEmpty ? (
        <section aria-label="Find apps" className="flex min-w-0 flex-wrap items-center gap-2.5 sm:gap-3">
          <div className="relative min-w-52 flex-1">
            <Search
              className="pointer-events-none absolute left-3 top-1/2 size-4 -translate-y-1/2 text-faint"
              aria-hidden="true"
            />
            <input
              type="search"
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder="Search deployments, repos, apps, or routes..."
              aria-label="Search deployments, repos, apps, or routes"
              className="h-9 w-full min-w-0 rounded-control border border-border bg-bg pl-9 pr-9 text-[13px] text-fg placeholder:text-faint transition-colors duration-120 ease-quiet focus:border-fg-2/40 focus:outline-none"
            />
            {query ? (
              <button
                type="button"
                onClick={() => setQuery("")}
                aria-label="Clear search"
                className="absolute right-2 top-1/2 grid size-6 -translate-y-1/2 place-items-center rounded text-faint transition-colors hover:bg-surface-2 hover:text-fg"
              >
                <X className="size-3.5" aria-hidden="true" />
              </button>
            ) : null}
          </div>

          {showSourceFilter ? (
            <div role="group" aria-label="Filter by source" className="inline-flex h-9 rounded-control border border-border bg-bg p-0.5">
              {(
                [
                  { id: "all", label: "All" },
                  { id: "local", label: "Containers" },
                  { id: "project", label: "Repos" },
                ] as const
              ).map((item) => {
                const active = sourceFilter === item.id;
                return (
                  <button
                    key={item.id}
                    type="button"
                    aria-pressed={active}
                    onClick={() => setSourceFilter(item.id)}
                    className={`rounded-[calc(var(--radius-control)-2px)] px-2.5 text-[12px] font-medium transition-colors duration-120 ease-quiet ${
                      active ? "bg-surface-2 text-fg shadow-sm" : "text-muted hover:text-fg"
                    }`}
                  >
                    {item.label}
                  </button>
                );
              })}
            </div>
          ) : null}

          <div
            role="group"
            aria-label="Filter apps by status"
            className="grid h-9 w-full min-w-0 grid-cols-3 rounded-control border border-border bg-bg p-0.5 sm:w-auto sm:shrink-0"
          >
            {FILTERS.map((item) => {
              const active = filter === item.id;
              const count = counts[item.id];
              return (
                <button
                  key={item.id}
                  type="button"
                  aria-pressed={active}
                  onClick={() => setFilter(item.id)}
                  className={`inline-flex min-w-0 items-center justify-center gap-1 rounded-[calc(var(--radius-control)-2px)] px-2 text-[12px] font-medium transition-colors duration-120 ease-quiet sm:gap-2 sm:px-3 ${
                    active ? "bg-surface-2 text-fg shadow-sm" : "text-muted hover:text-fg"
                  }`}
                >
                  <span className="truncate">{item.label}</span>
                  <span className={`shrink-0 font-mono text-[11px] tabular-nums ${active ? "text-fg-2" : "text-faint"}`}>
                    {count}
                  </span>
                </button>
              );
            })}
          </div>
        </section>
      ) : null}

      {isEmpty ? (
        <EmptyState
          title="No apps yet"
          icon={<Boxes aria-hidden="true" className="size-6" />}
          hint="Deploy container images directly or connect a GitHub repository with a Nix flake contract."
          action={
            canOperate ? (
              <div className="flex flex-wrap items-center justify-center gap-2">
                <Button variant="primary" asChild>
                  <Link to="/deployments/new">
                    <Plus aria-hidden="true" />
                    New deployment
                  </Link>
                </Button>
                <Button variant="default" asChild>
                  <Link to="/projects/new">
                    <GitBranch aria-hidden="true" />
                    Connect repo
                  </Link>
                </Button>
              </div>
            ) : undefined
          }
        />
      ) : null}

      {noMatches ? (
        <div className="flex min-w-0 flex-col items-center justify-center rounded-lg border border-dashed border-border bg-bg px-4 py-10 text-center sm:px-6 sm:py-12">
          <p className="m-0 text-sm font-medium text-fg">No matching apps</p>
          <p className="m-0 mt-1 max-w-sm text-xs leading-relaxed text-muted">
            Try another search term or clear your filters.
          </p>
          {isFiltering ? (
            <Button
              type="button"
              variant="ghost"
              size="sm"
              className="mt-3 border border-border"
              onClick={() => {
                setQuery("");
                setFilter("all");
                setSourceFilter("all");
              }}
            >
              <X aria-hidden="true" />
              Clear filters
            </Button>
          ) : null}
        </div>
      ) : null}

      {hasResults && filteredDeployments.length > 0 ? (
        <section aria-label="Deployments" className="flex min-w-0 flex-col gap-3">
          <SectionHeader title="Deployments" count={filteredDeployments.length} />
          <div className="flex min-w-0 flex-col gap-2.5 sm:gap-3">
            {filteredDeployments.map((deployment) => (
              <DeploymentSection
                key={deployment.name}
                card={deployment}
                canOperate={canOperate}
                defaultExpanded={autoExpandAll}
                targeted={targetHashId === `deploy-${deployment.name}`}
              />
            ))}
          </div>
        </section>
      ) : null}

      {hasResults && filteredUngrouped.length > 0 ? (
        <section aria-label="Apps not assigned to a deployment" className="flex min-w-0 flex-col gap-3">
          <div className="min-w-0">
            <SectionHeader title="Not in a deployment" count={filteredUngrouped.length} />
            <p className="m-0 mt-1 text-xs leading-relaxed text-muted">
              These apps run independently. Group them into a deployment to manage them together.
            </p>
          </div>
          <div className="min-w-0">
            <GroupForm apps={filteredUngrouped} canOperate={canOperate} onGrouped={setNotice} />
          </div>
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
