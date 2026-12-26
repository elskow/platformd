import { useState } from "react";
import { Link } from "@tanstack/react-router";
import { LoaderCircle, Plus, RefreshCw, Terminal } from "lucide-react";

import { ApiError } from "../api/client";
import { useDashboard, useReconcile, useSession } from "../api/hooks";
import { SectionHeader } from "@/components/apps/section-header";
import { Attention } from "@/components/dashboard/Attention";
import { DashboardStats, Spark } from "@/components/dashboard/Stats";
import { PageActions, PageHead, PageSub, RetryEmpty } from "@/components/page";
import { RecentActivity } from "@/components/recent-activity";
import { RecentActivitySkeleton } from "@/components/recent-activity-skeleton";
import { DashboardSkeleton } from "@/components/skeletons";
import { Button } from "@/components/ui/button";

export function DashboardPage() {
  const session = useSession();
  const dashboard = useDashboard();
  const reconcile = useReconcile();
  const [rangeMinutes, setRangeMinutes] = useState<15 | 60 | null>(null);
  const [hoveredAt, setHoveredAt] = useState<number | null>(null);

  const canOperate = session.data?.can_operate ?? false;

  if (dashboard.isPending) {
    return (
      <>
        <DashboardSkeleton />
        {session.data?.role === "owner" ? <RecentActivitySkeleton /> : null}
      </>
    );
  }

  if (dashboard.isError) {
    const message =
      dashboard.error instanceof ApiError ? dashboard.error.message : "Could not read server information.";

    return <RetryEmpty message={message} onRetry={() => void dashboard.refetch()} />;
  }

  const { summary, attention, attention_total, project_issues, unmanaged } = dashboard.data;

  const charts = [
    {
      title: "Memory usage",
      meta: summary.has_history ? `Last ${summary.window_minutes}` : "Collecting readings…",
      label: "Memory usage over time",
      chart: summary.memory_chart,
      empty: "Memory readings will appear here shortly.",
      unit: "%" as const,
    },
    {
      title: "Incoming requests",
      meta: summary.has_nginx ? `Last ${summary.window_minutes}` : "Request data unavailable",
      label: "Incoming requests over time",
      chart: summary.requests_chart,
      empty: "Waiting for incoming requests.",
      unit: "" as const,
    },
  ];

  return (
    <div className="flex flex-col gap-6">
      {/* Page heading */}
      <PageHead>
        <div>
          <h1>Dashboard</h1>
          <PageSub>Monitor your server and manage your running apps.</PageSub>
        </div>

        {canOperate ? (
          <PageActions>
            <Button type="button" variant="default" disabled={reconcile.isPending} onClick={() => reconcile.mutate()}>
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

      {/* Server overview */}
      <DashboardStats summary={summary} />

      {/* Resource and traffic charts */}
      <section aria-label="Server activity" className="flex flex-col gap-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <span className="text-[11.5px] font-medium text-muted">
            Hover either chart to inspect synced timestamps
          </span>
          <div
            role="group"
            aria-label="Chart time range"
            className="inline-flex items-center rounded-control border border-border bg-bg p-0.5 text-[11px] font-mono"
          >
            {([
              { value: 15, label: "15m" },
              { value: 60, label: "1h" },
              { value: null, label: "All" },
            ] as const).map((option) => (
              <button
                key={option.label}
                type="button"
                aria-pressed={rangeMinutes === option.value}
                onClick={() => setRangeMinutes(option.value)}
                className={`cursor-pointer rounded-[4px] px-2 py-0.5 transition-colors ${
                  rangeMinutes === option.value
                    ? "bg-surface-2 font-medium text-fg"
                    : "bg-transparent text-muted hover:text-fg"
                }`}
              >
                {option.label}
              </button>
            ))}
          </div>
        </div>

        <div className="grid grid-cols-2 gap-4 [@media(max-width:820px)]:grid-cols-1">
          {charts.map((card) => (
            <section key={card.title} className="flex min-w-0 flex-col rounded-lg border border-border bg-bg p-4">
              <div className="mb-4 flex items-center justify-between gap-3">
                <h2 className="m-0 text-[13px] font-semibold text-fg">{card.title}</h2>

                <span className="shrink-0 font-mono text-[11px] text-muted">{card.meta}</span>
              </div>

              <div className="mt-auto">
                <Spark
                  chart={card.chart}
                  label={card.label}
                  empty={card.empty}
                  unit={card.unit}
                  rangeMinutes={rangeMinutes}
                  hoveredAt={hoveredAt}
                  onHoverAt={setHoveredAt}
                />
              </div>
            </section>
          ))}
        </div>
      </section>

      {/* Apps requiring attention */}
      <Attention rows={attention} projectIssues={project_issues} total={attention_total} canOperate={canOperate} />

      {/* Recent user activity */}
      <RecentActivity />

      {/* Apps running outside platform management */}
      {unmanaged.length > 0 ? (
        <section className="min-w-0">
          <SectionHeader title="Unmanaged apps" count={unmanaged.length} />

          <div className="rounded-lg border border-border bg-bg p-4">
            <p className="m-0 text-xs leading-relaxed text-muted">
              These apps are running on your server but aren't managed by the platform. Add them to{" "}
              <code className="font-mono text-fg-2">apps.yaml</code> to manage them here, or stop and remove them
              directly on the server.
            </p>

            <ul className="m-0 mt-3 flex list-none flex-wrap gap-2 p-0">
              {unmanaged.map((unit) => (
                <li
                  key={unit}
                  className="inline-flex items-center gap-1.5 rounded-control border border-border bg-surface-2/60 px-2 py-1 font-mono text-xs text-fg-2"
                >
                  <Terminal className="size-3 text-faint" aria-hidden="true" />
                  {unit}
                </li>
              ))}
            </ul>
          </div>
        </section>
      ) : null}
    </div>
  );
}
