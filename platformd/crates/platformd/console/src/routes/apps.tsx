import { Link, useLocation } from "@tanstack/react-router";
import { useEffect, useMemo, useState } from "react";
import {
  ArrowsClockwise,
  CircleNotch,
  Cube,
  GitBranch,
  Plus,
  Warning,
} from "@phosphor-icons/react";

import { useApps, useReconcile, useSession } from "../api/hooks";
import type { DeploymentCard } from "../api/client";
import { ApiError } from "../api/client";

import { DeploymentSection } from "@/components/apps/deployment-section";
import { isAttention, matchesApp, type FilterState } from "@/components/apps/filters";
import { SectionHeader } from "@/components/apps/section-header";
import { EmptyState, PageActions, PageHead, PageStack, PageSub } from "@/components/page";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { NoMatchesState, SearchInput, SegmentedFilter } from "@/components/ui/filter-bar";
import { useToast } from "@/components/ui/toast";
import { AppsSkeleton } from "@/components/skeletons";
import { errorMessage } from "@/lib/errors";

import { GroupForm } from "./group-form";

type SourceFilter = "all" | "local" | "project";

const SOURCE_FILTERS: { id: SourceFilter; label: string }[] = [
  { id: "all", label: "All" },
  { id: "local", label: "Containers" },
  { id: "project", label: "Repos" },
];

export function AppsPage() {
  const apps = useApps();
  const session = useSession();
  const reconcile = useReconcile();
  const location = useLocation();
  const toast = useToast();

  const canOperate = session.data?.can_operate ?? false;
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

  const statusFilters = useMemo(
    () => [
      { id: "all" as const, label: "All apps", count: counts.all },
      { id: "running" as const, label: "Running", count: counts.running },
      { id: "attention" as const, label: "Needs attention", count: counts.attention },
    ],
    [counts],
  );

  const hasLocalDeployments = useMemo(
    () =>
      (apps.data?.deployments.some((d) => !d.project) ?? false) ||
      (apps.data?.ungrouped.length ?? 0) > 0,
    [apps.data],
  );
  const hasProjects = useMemo(
    () => apps.data?.deployments.some((d) => Boolean(d.project)) ?? false,
    [apps.data],
  );
  const showSourceFilter = hasLocalDeployments && hasProjects;

  const { filteredDeployments, filteredUngrouped } = useMemo(() => {
    if (!apps.data) return { filteredDeployments: [], filteredUngrouped: [] };
    const search = query.trim().toLowerCase();

    const filteredDeployments = apps.data.deployments
      .map((deployment) => {
        const isRepoBacked = Boolean(deployment.project);
        if (sourceFilter === "local" && isRepoBacked) return null;
        if (sourceFilter === "project" && !isRepoBacked) return null;

        const metaHay = `${deployment.name} ${deployment.project?.repo ?? ""} ${deployment.project?.branch ?? ""}`.toLowerCase();
        const cardMatches = search !== "" && metaHay.includes(search);
        const members = deployment.members.filter((app) => matchesApp(app, cardMatches ? "" : search, filter));

        const needsAttention =
          deployment.project?.state === "error" ||
          deployment.project?.state === "stale";
        if (deployment.members.length === 0 && isRepoBacked) {
          const statusOk =
            filter === "all" || (filter === "attention" && needsAttention);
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

  const targetHashId = useMemo(() => {
    if (!location.hash) return null;
    const raw = location.hash.replace(/^#/, "");
    try {
      return decodeURIComponent(raw);
    } catch {
      return raw;
    }
  }, [location.hash]);

  useEffect(() => {
    if (!targetHashId || !apps.data) return;
    document.getElementById(targetHashId)?.scrollIntoView({ behavior: "smooth", block: "start" });
  }, [targetHashId, apps.data]);

  if (apps.isPending) return <AppsSkeleton />;

  if (apps.isError) {
    const message = apps.error instanceof ApiError ? apps.error.message : "Could not load apps.";
    return (
      <EmptyState
        title={message}
        icon={<Warning aria-hidden="true" className="size-6" />}
        hint="The console could not reach the server."
        action={
          <Button type="button" onClick={() => void apps.refetch()}>
            <ArrowsClockwise aria-hidden="true" />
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
    <PageStack>
      <PageHead>
        <div className="min-w-0">
          <h1>Apps</h1>
          <PageSub>Manage container deployments, connected GitHub Nix repositories, routes, and secrets.</PageSub>
        </div>

        {canOperate ? (
          <PageActions className="w-full sm:w-auto">
            <Button
              type="button"
              variant="default"
              className="flex-1 sm:flex-initial"
              disabled={reconcile.isPending}
              onClick={() => {
                reconcile.mutate(undefined, {
                  onSuccess: () => toast.success("All apps have been synced with their configuration."),
                  onError: (error) => toast.error(errorMessage(error, "Could not sync apps. Please try again.")),
                });
              }}
            >
              {reconcile.isPending ? (
                <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
              ) : (
                <ArrowsClockwise aria-hidden="true" />
              )}
              {reconcile.isPending ? "Syncing…" : "Sync now"}
            </Button>

            <Button variant="default" className="flex-1 sm:flex-initial" asChild>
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
      </PageHead>

      {hasProjects && view.local_headroom && view.limits ? (
        <Card className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1 px-4 py-2.5 text-[12px] text-muted">
          <span className="inline-flex items-center gap-2">
            <span>Remaining for container deployments</span>
            <span className="font-mono tabular-nums text-fg-2">
              {view.local_headroom.mib} MiB · {view.local_headroom.apps} apps
            </span>
          </span>
          <span className="text-faint">
            Fleet limit {view.limits.budget_mib} MiB · {view.limits.max_apps} apps
          </span>
        </Card>
      ) : null}

      {!isEmpty ? (
        <section aria-label="Find apps" className="flex min-w-0 flex-wrap items-center gap-2.5 sm:gap-3">
          <SearchInput
            value={query}
            onValueChange={setQuery}
            placeholder="Search deployments, repos, apps, or routes…"
            ariaLabel="Search deployments, repos, apps, or routes"
            clearLabel="Clear search"
          />

          {showSourceFilter ? (
            <SegmentedFilter
              ariaLabel="Filter by source"
              options={SOURCE_FILTERS}
              value={sourceFilter}
              onValueChange={setSourceFilter}
            />
          ) : null}

          <SegmentedFilter
            ariaLabel="Filter apps by status"
            options={statusFilters}
            value={filter}
            onValueChange={setFilter}
            stretch
            className="w-full sm:inline-flex sm:w-auto sm:shrink-0"
          />
        </section>
      ) : null}

      {isEmpty ? (
        <EmptyState
          title="No apps yet"
          icon={<Cube aria-hidden="true" className="size-6" />}
          hint="Deploy container images directly or connect a GitHub repository with a Nix flake contract."
          action={
            canOperate ? (
              <>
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
              </>
            ) : undefined
          }
        />
      ) : null}

      {noMatches ? (
        <NoMatchesState
          title="No matching apps"
          hint="Try another search term or clear your filters."
          onClear={
            isFiltering
              ? () => {
                  setQuery("");
                  setFilter("all");
                  setSourceFilter("all");
                }
              : undefined
          }
        />
      ) : null}

      {hasResults && filteredDeployments.length > 0 ? (
        <section aria-label="Deployments" className="flex min-w-0 flex-col gap-3">
          <SectionHeader title="Deployments" count={filteredDeployments.length} />
          <div className="flex min-w-0 flex-col gap-3">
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
            <p className="m-0 text-[13px] leading-relaxed text-muted">
              These apps run independently. Group them into a deployment to manage them together.
            </p>
          </div>
          <div className="min-w-0">
            <GroupForm apps={filteredUngrouped} canOperate={canOperate} onGrouped={(message) => toast.success(message)} />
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
    </PageStack>
  );
}
