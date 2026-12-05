import { Link } from "@tanstack/react-router";
import { LoaderCircle, Plus, RefreshCw, Terminal } from "lucide-react";

import { ApiError } from "../api/client";
import { useDashboard, useReconcile, useSession } from "../api/hooks";
import { SectionHeader } from "@/components/apps/section-header";
import { Attention } from "@/components/dashboard/Attention";
import { DashboardStats, Spark } from "@/components/dashboard/Stats";
import { PageActions, PageHead, PageSub, RetryEmpty } from "@/components/page";
import { RecentActivity } from "@/components/recent-activity";
import { DashboardSkeleton } from "@/components/skeletons";
import { Button } from "@/components/ui/button";

export function DashboardPage() {
  const session = useSession();
  const dashboard = useDashboard();
  const reconcile = useReconcile();
  const canOperate = session.data?.can_operate ?? false;

  if (dashboard.isPending) {
    return <DashboardSkeleton />;
  }
  if (dashboard.isError) {
    const message = dashboard.error instanceof ApiError ? dashboard.error.message : "Could not read node health.";
    return <RetryEmpty message={message} onRetry={() => void dashboard.refetch()} />;
  }

  const { summary, attention, attention_total, unmanaged } = dashboard.data;

  const charts = [
    {
      title: "Memory in use",
      meta: summary.has_history ? `${summary.samples} samples · ${summary.window_minutes}` : "collecting...",
      label: "Memory usage over recent samples",
      chart: summary.memory_chart,
      empty: "First readings appear within a few seconds.",
      unit: "%" as const,
    },
    {
      title: "Requests at the edge",
      meta: summary.has_nginx ? `nginx · ${summary.samples} samples` : "endpoint unreachable",
      chart: summary.requests_chart,
      label: "Requests per sample over recent samples",
      empty: "Waiting for traffic. Counts come from the web server.",
      unit: "" as const,
    },
  ];

  return (
    <div className="flex flex-col gap-6">
      <PageHead>
        <div>
          <h1>Dashboard</h1>
          <PageSub>Node health on one screen. Open an app to inspect state and logs.</PageSub>
        </div>
        {canOperate ? (
          <PageActions>
            <Button
              type="button"
              variant="default"
              disabled={reconcile.isPending}
              onClick={() => reconcile.mutate()}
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

      <DashboardStats summary={summary} />

      <div className="grid grid-cols-2 gap-4 [@media(max-width:820px)]:grid-cols-1">
        {charts.map((card) => (
          <section key={card.title} className="flex flex-col rounded-lg border border-border bg-bg p-4">
            <div className="mb-3 flex items-baseline justify-between gap-2">
              <h2 className="m-0 text-[12.5px] font-medium text-fg">{card.title}</h2>
              <span className="truncate font-mono text-[11px] text-muted">{card.meta}</span>
            </div>
            <div className="mt-auto">
              <Spark chart={card.chart} label={card.label} empty={card.empty} unit={card.unit} />
            </div>
          </section>
        ))}
      </div>

      <Attention rows={attention} total={attention_total} canOperate={canOperate} />

      <RecentActivity />

      {unmanaged.length > 0 ? (
        <section>
          <SectionHeader title="Unmanaged units" count={unmanaged.length} />
          <div className="rounded-lg border border-border bg-bg p-4">
            <p className="m-0 text-[12px] text-muted">
              Running on this node without a declaration in <code className="font-mono text-fg-2">apps.yaml</code>. Stop
              and remove them on the node, or declare them to bring them under management.
            </p>
            <ul className="m-0 mt-3 flex list-none flex-wrap gap-1.5 p-0">
              {unmanaged.map((unit) => (
                <li
                  key={unit}
                  className="inline-flex items-center gap-1.5 rounded-control border border-border bg-surface-2/60 px-2 py-0.5 font-mono text-[12px] text-fg-2"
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
