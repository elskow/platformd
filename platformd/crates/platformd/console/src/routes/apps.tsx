import { Link, useLocation } from "@tanstack/react-router";
import { useEffect, useMemo, useState } from "react";
import { Boxes, LoaderCircle, Plus, RefreshCw, RotateCw, Search, TriangleAlert, X } from "lucide-react";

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

export function AppsPage() {
  const apps = useApps();
  const session = useSession();
  const reconcile = useReconcile();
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
        {canOperate ? (
          <PageActions>
            <Button
              type="button"
              variant="default"
              disabled={reconcile.isPending}
              onClick={() =>
                reconcile.mutate(undefined, {
                  onSuccess: () => setGrouped("Reconciled fleet state."),
                })
              }
            >
              {reconcile.isPending ? (
                <LoaderCircle aria-hidden="true" className="motion-safe:animate-spin" />
              ) : (
                <RefreshCw aria-hidden="true" />
              )}
              {reconcile.isPending ? "Syncing…" : "Sync now"}
            </Button>
            <Button variant="primary" asChild>
              <Link to="/deployments/new">
                <Plus aria-hidden="true" />
                New deployment
              </Link>
            </Button>
          </PageActions>
        ) : null}
      </PageHead>

      {grouped ? (
        <Notice tone="notice" onDismiss={() => setGrouped(null)}>
          {grouped}
        </Notice>
      ) : null}
      {reconcile.isError ? (
        <Notice tone="error" onDismiss={() => reconcile.reset()}>
          {reconcile.error instanceof ApiError ? reconcile.error.message : "Sync failed."}
        </Notice>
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
                  <span className="font-mono text-[11px] tabular-nums text-faint">{item.count}</span>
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
            canOperate ? (
              <Button variant="primary" asChild>
                <Link to="/deployments/new">
                  <Plus aria-hidden="true" />
                  New deployment
                </Link>
              </Button>
            ) : undefined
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
