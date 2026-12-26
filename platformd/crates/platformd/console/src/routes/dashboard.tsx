import { Link } from "@tanstack/react-router";
import { LoaderCircle, Plus, RefreshCw, Terminal } from "lucide-react";

import { ApiError } from "../api/client";
import { useDashboard, useReconcile, useSession } from "../api/hooks";
import { SectionHeader } from "@/components/apps/section-header";
import { ActivityCharts } from "@/components/dashboard/ActivityCharts";
import { Attention } from "@/components/dashboard/Attention";
import { DashboardStats } from "@/components/dashboard/Stats";
import { PageActions, PageHead, PageSub, RetryEmpty } from "@/components/page";
import { RecentActivity } from "@/components/recent-activity";
import { RecentActivitySkeleton } from "@/components/recent-activity-skeleton";
import { DashboardSkeleton } from "@/components/skeletons";
import { Button } from "@/components/ui/button";

export function DashboardPage() {
  const session = useSession();
  const dashboard = useDashboard();
  const reconcile = useReconcile();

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
      <ActivityCharts summary={summary} />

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
