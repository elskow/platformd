import { Link } from "@tanstack/react-router";
import { ArrowsClockwise, CircleNotch, Plus, TerminalWindow } from "@phosphor-icons/react";

import { ApiError } from "../api/client";
import { useDashboard, useReconcile, useSession } from "../api/hooks";
import { SectionHeader } from "@/components/apps/section-header";
import { ActivityCharts } from "@/components/dashboard/ActivityCharts";
import { Attention } from "@/components/dashboard/Attention";
import { DashboardStats } from "@/components/dashboard/Stats";
import { PageActions, PageHead, PageStack, PageSub, RetryEmpty } from "@/components/page";
import { RecentActivity } from "@/components/recent-activity";
import { DashboardSkeleton } from "@/components/skeletons-collections";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Tooltip } from "@/components/ui/tooltip";

export function DashboardPage() {
  const session = useSession();
  const dashboard = useDashboard();
  const reconcile = useReconcile();

  const canOperate = session.data?.can_operate ?? false;

  if (dashboard.isPending) {
    return <DashboardSkeleton showActivity={session.data?.role === "owner"} />;
  }

  if (dashboard.isError) {
    const message =
      dashboard.error instanceof ApiError ? dashboard.error.message : "Could not read server information.";

    return <RetryEmpty message={message} onRetry={() => void dashboard.refetch()} />;
  }

  const { summary, attention, attention_total, project_issues, unmanaged } = dashboard.data;

  return (
    <PageStack>
      <PageHead>
        <div className="min-w-0 flex-1">
          <div className="flex items-center justify-between gap-3">
            <h1>Dashboard</h1>
            {canOperate ? (
              <PageActions className="shrink-0 flex-nowrap">
                <Tooltip content={reconcile.isPending ? "Syncing…" : "Sync now"} side="bottom">
                  <Button
                    type="button"
                    variant="default"
                    size="sm"
                    aria-label="Sync now"
                    className="shrink-0 sm:h-8 sm:px-3 sm:text-[13px] [@media(max-width:480px)]:px-2"
                    disabled={reconcile.isPending}
                    onClick={() => reconcile.mutate()}
                  >
                    {reconcile.isPending ? (
                      <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
                    ) : (
                      <ArrowsClockwise aria-hidden="true" />
                    )}
                    <span className="[@media(max-width:480px)]:sr-only">
                      {reconcile.isPending ? "Syncing…" : "Sync now"}
                    </span>
                  </Button>
                </Tooltip>

                <Button variant="primary" size="sm" className="sm:h-8 sm:px-3 sm:text-[13px]" asChild>
                  <Link to="/deployments/new">
                    <Plus aria-hidden="true" />
                    <span className="[@media(max-width:480px)]:hidden">New deployment</span>
                    <span className="hidden [@media(max-width:480px)]:inline">Deploy</span>
                  </Link>
                </Button>
              </PageActions>
            ) : null}
          </div>
          <PageSub>Monitor your server and manage your running apps.</PageSub>
        </div>
      </PageHead>

      <DashboardStats summary={summary} />

      <ActivityCharts summary={summary} />

      <Attention rows={attention} projectIssues={project_issues} total={attention_total} canOperate={canOperate} />

      <RecentActivity />

      {unmanaged.length > 0 ? (
        <section className="min-w-0">
          <SectionHeader title="Unmanaged apps" count={unmanaged.length} />

          <Card>
            <CardContent>
              <p className="m-0 text-[13px] leading-relaxed text-muted">
                These apps are running on your server but aren&apos;t managed by the platform. Add them to{" "}
                <code className="font-mono text-fg-2">apps.yaml</code> to manage them here, or stop and remove them
                directly on the server.
              </p>

              <ul className="m-0 mt-3 flex list-none flex-wrap gap-2 p-0">
                {unmanaged.map((unit) => (
                  <li
                    key={unit}
                    className="inline-flex items-center gap-1.5 rounded-code border border-border bg-surface-2 px-2 py-1 font-mono text-[12px] text-fg-2"
                  >
                    <TerminalWindow className="size-3.5 text-faint" aria-hidden="true" />
                    {unit}
                  </li>
                ))}
              </ul>
            </CardContent>
          </Card>
        </section>
      ) : null}
    </PageStack>
  );
}
