import type { ReactNode } from "react";
import { PageActions, PageHead, PageStack, PageSub } from "@/components/page";
import { RecentActivitySkeleton } from "@/components/recent-activity-skeleton";
import { Card, CardContent } from "@/components/ui/card";
import { Skeleton } from "@/components/ui/skeleton";

function Status({ label, className, children }: { label: string; className?: string; children: ReactNode }) {
  return (
    <div role="status" aria-busy="true" aria-label={label} className={className}>
      <span className="sr-only">{label}</span>
      {children}
    </div>
  );
}

export function SkeletonStats({ cells = 3, className = "" }: { cells?: number; className?: string }) {
  return (
    <div
      className={`grid grid-cols-3 gap-px overflow-hidden rounded-card border border-border bg-border [@media(max-width:820px)]:grid-cols-1 ${className}`}
    >
      {Array.from({ length: cells }, (_, index) => (
        <div key={index} className="bg-surface p-4 sm:p-5">
          <Skeleton className="h-3 w-24" />
          <Skeleton className="mt-2.5 h-6 w-16" />
          <Skeleton className="mt-2 h-3 w-32" />
        </div>
      ))}
    </div>
  );
}

export function SkeletonToolbar({ compact = false, className = "" }: { compact?: boolean; className?: string }) {
  return (
    <div className={`flex flex-wrap items-center justify-between gap-2.5 sm:gap-3 ${className}`}>
      <Skeleton className={compact ? "h-8 w-full max-w-md rounded-control" : "h-8 w-full min-w-52 flex-1 rounded-control"} />
      {compact ? null : <Skeleton className="h-8 w-64 shrink-0 rounded-control [@media(max-width:820px)]:w-full" />}
    </div>
  );
}

export function SkeletonListCard({
  rows = 4,
  header = true,
  className = "",
  row,
}: {
  rows?: number;
  header?: boolean;
  className?: string;
  row?: (index: number) => ReactNode;
}) {
  return (
    <div className={`overflow-hidden rounded-card border border-border bg-surface ${className}`}>
      {header ? (
        <div className="border-b border-border bg-surface-2/50 px-4 py-2.5">
          <Skeleton className="h-3.5 w-28" />
        </div>
      ) : null}
      <div className="divide-y divide-border">
        {Array.from({ length: rows }, (_, index) => (
          <div key={index} className="flex items-center justify-between gap-4 px-4 py-3">
            {row ? (
              row(index)
            ) : (
              <>
                <div className="flex items-center gap-3">
                  <Skeleton className="size-7 rounded-full" />
                  <Skeleton className="h-4 w-28" />
                </div>
                <Skeleton className="h-7 w-20 rounded-control" />
              </>
            )}
          </div>
        ))}
      </div>
    </div>
  );
}

const MEMBER_GRID =
  "grid min-w-0 grid-cols-[minmax(0,1.4fr)_6.5rem_minmax(0,1fr)_6.5rem_11.5rem] items-center gap-x-4 gap-y-1.5 [@media(max-width:820px)]:grid-cols-[minmax(0,1fr)_auto] [@media(max-width:820px)]:gap-x-3 [@media(max-width:820px)]:gap-y-1";

function MemberRowSkeleton({
  nameWidth,
  kindWidth,
  hasRoute,
}: {
  nameWidth: string;
  kindWidth: string;
  hasRoute: boolean;
}) {
  return (
    <div className="px-3.5 py-2.5 sm:px-4">
      <div className={MEMBER_GRID}>
        <div className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1">
          <Skeleton className={`h-3.5 ${nameWidth}`} />
          <Skeleton className={`h-3 ${kindWidth}`} />
        </div>

        <div className="flex items-center gap-2 [@media(max-width:820px)]:justify-self-end">
          <Skeleton className="size-2 shrink-0 rounded-full" />
          <Skeleton className="h-3 w-14" />
        </div>

        <div
          className={
            hasRoute
              ? "min-w-0 [@media(max-width:820px)]:col-start-1 [@media(max-width:820px)]:row-start-2"
              : "min-w-0 [@media(max-width:820px)]:hidden"
          }
        >
          {hasRoute ? <Skeleton className="h-3 w-36 max-w-full" /> : null}
        </div>

        <div className="[@media(max-width:820px)]:col-start-2 [@media(max-width:820px)]:row-start-2 [@media(max-width:820px)]:justify-self-end">
          <Skeleton className="h-3 w-14" />
        </div>

        <div className="flex items-center justify-end gap-2 [@media(max-width:820px)]:hidden">
          <Skeleton className="h-6 w-12 rounded-control" />
          <Skeleton className="h-6 w-16 rounded-control" />
        </div>
      </div>
    </div>
  );
}

function DeploymentCardSkeleton({
  titleWidth,
  repoMeta = false,
  rows,
}: {
  titleWidth: string;
  repoMeta?: boolean;
  rows: readonly { nameWidth: string; kindWidth: string; hasRoute: boolean }[];
}) {
  return (
    <section className="min-w-0 overflow-hidden rounded-card border border-border bg-surface">
      <div className="flex min-w-0 items-center justify-between gap-3 border-b border-border bg-surface-2/35 px-3.5 py-2.5 sm:px-4">
        <div className="flex min-w-0 flex-1 items-center gap-2.5">
          <Skeleton className="size-3 shrink-0" />
          <Skeleton className="size-3.5 shrink-0" />
          <div className="flex min-w-0 flex-1 flex-col gap-1.5">
            <div className="flex flex-wrap items-center gap-x-2.5 gap-y-1">
              <Skeleton className={`h-3.5 ${titleWidth}`} />
              <Skeleton className="h-3 w-16" />
              <Skeleton className="h-3 w-12" />
            </div>
            {repoMeta ? <Skeleton className="hidden h-3 w-56 max-w-full sm:block" /> : null}
          </div>
        </div>
        <div className="flex shrink-0 items-center gap-1.5">
          <Skeleton className="h-7 w-18 rounded-control" />
          <Skeleton className="size-7 rounded-control" />
        </div>
      </div>
      <div className="divide-y divide-border">
        {rows.map((row, index) => (
          <MemberRowSkeleton key={index} {...row} />
        ))}
      </div>
    </section>
  );
}

export function AppsSkeleton() {
  return (
    <PageStack>
      <PageHead>
        <div className="min-w-0">
          <h1>Apps</h1>
          <PageSub className="hidden sm:block">
            Manage container deployments, connected GitHub Nix repositories, routes, and secrets.
          </PageSub>
        </div>
        <PageActions className="w-full flex-nowrap sm:w-auto">
          <Skeleton className="h-8 w-9 shrink-0 rounded-control sm:w-24" />
          <Skeleton className="h-8 flex-1 rounded-control sm:w-28 sm:flex-initial" />
          <Skeleton className="h-8 flex-1 rounded-control sm:w-36 sm:flex-initial" />
        </PageActions>
      </PageHead>

      <Status label="Loading apps" className="flex flex-col gap-5 sm:gap-6">
        <div className="flex min-w-0 flex-wrap items-center gap-2.5 sm:gap-3">
          <Skeleton className="h-8 w-full min-w-52 flex-1 rounded-control" />
          <div className="hidden items-center gap-2.5 [@media(min-width:821px)]:flex">
            <Skeleton className="h-8 w-44 rounded-control" />
            <Skeleton className="h-8 w-56 rounded-control" />
          </div>
          <div className="hidden w-full grid-cols-2 gap-2 [@media(max-width:820px)]:grid">
            <Skeleton className="h-8 w-full rounded-control" />
            <Skeleton className="h-8 w-full rounded-control" />
          </div>
        </div>

        <section className="flex min-w-0 flex-col gap-3">
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <h2 className="m-0 text-[14px] font-semibold tracking-[-0.015em] text-fg">Deployments</h2>
              <Skeleton className="h-5 w-6 rounded-full" />
            </div>
            <Skeleton className="h-3.5 w-36" />
          </div>

          <div className="flex flex-col gap-3">
            <DeploymentCardSkeleton
              titleWidth="w-24"
              repoMeta
              rows={[
                { nameWidth: "w-28", kindWidth: "w-16", hasRoute: true },
                { nameWidth: "w-24", kindWidth: "w-20", hasRoute: false },
              ]}
            />
            <DeploymentCardSkeleton
              titleWidth="w-20"
              rows={[
                { nameWidth: "w-20", kindWidth: "w-16", hasRoute: true },
                { nameWidth: "w-16", kindWidth: "w-20", hasRoute: false },
              ]}
            />
          </div>
        </section>
      </Status>
    </PageStack>
  );
}

const STAT_GRID =
  "grid grid-cols-4 gap-px overflow-hidden rounded-card border border-border bg-border [@media(max-width:820px)]:grid-cols-2";
const STAT_CELL = "flex min-w-0 flex-col justify-between bg-surface p-4 sm:p-5";

function StatSkeleton({ meter }: { meter: boolean }) {
  return (
    <div className={STAT_CELL}>
      <div className="flex items-center justify-between gap-2">
        <Skeleton className="h-3 w-20" />
        <Skeleton className="size-4" />
      </div>
      <Skeleton className="mt-2.5 h-7 w-16" />
      <Skeleton className="mt-2 h-3 w-28 max-w-full" />
      {meter ? <Skeleton className="mt-3 h-1.5 w-full rounded-full" /> : null}
    </div>
  );
}

function ChartSkeleton({ title }: { title: string }) {
  return (
    <Card className="flex min-w-0 flex-col">
      <CardContent className="flex flex-1 flex-col">
        <div className="mb-4 flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <h2 className="m-0 text-[13px] font-semibold text-fg">{title}</h2>
            <Skeleton className="h-5 w-14 rounded-full" />
          </div>
          <Skeleton className="h-3.5 w-28" />
        </div>

        <div className="mt-auto">
          <div className="flex gap-2.5">
            <div
              aria-hidden="true"
              className="flex h-28 w-9 shrink-0 flex-col items-end justify-between py-0.5"
            >
              <Skeleton className="h-2.5 w-7" />
              <Skeleton className="h-2.5 w-6" />
              <Skeleton className="h-2.5 w-5" />
            </div>

            <div className="relative flex h-28 min-w-0 flex-1 flex-col justify-between overflow-hidden rounded-code border border-border/50 bg-bg/40 py-2">
              <div className="border-t border-dashed border-border" />
              <div className="border-t border-dashed border-border" />
              <div className="border-t border-dashed border-border" />
              <div
                aria-hidden="true"
                className="skeleton absolute inset-x-0 bottom-0 h-14 rounded-none opacity-35 [clip-path:polygon(0_72%,18%_54%,38%_62%,58%_38%,78%_48%,100%_28%,100%_100%,0_100%)]"
              />
            </div>
          </div>

          <div className="mt-1.5 flex items-center justify-between pl-11">
            <Skeleton className="h-2.5 w-10" />
            <Skeleton className="h-2.5 w-10" />
            <Skeleton className="h-2.5 w-8" />
          </div>

          <div className="mt-2.5 flex items-center justify-between border-t border-border pt-2">
            <Skeleton className="h-3 w-12" />
            <Skeleton className="h-3 w-12" />
            <Skeleton className="h-3 w-12" />
          </div>
        </div>
      </CardContent>
    </Card>
  );
}

export function DashboardSkeleton({ showActivity = false }: { showActivity?: boolean }) {
  return (
    <PageStack>
      <PageHead>
        <div className="min-w-0 flex-1">
          <div className="flex items-center justify-between gap-3">
            <h1>Dashboard</h1>
            <PageActions className="shrink-0 flex-nowrap">
              <Skeleton className="h-8 w-24 rounded-control [@media(max-width:480px)]:w-8" />
              <Skeleton className="h-8 w-32 rounded-control [@media(max-width:480px)]:w-20" />
            </PageActions>
          </div>
          <PageSub>Monitor your server and manage your running apps.</PageSub>
        </div>
      </PageHead>

      <Status label="Loading node health" className="flex flex-col gap-5 sm:gap-6">
        <div className={STAT_GRID}>
          <StatSkeleton meter={false} />
          <StatSkeleton meter={true} />
          <StatSkeleton meter={false} />
          <StatSkeleton meter={false} />
        </div>

        <section className="flex flex-col gap-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <Skeleton className="h-3 w-52 max-w-full" />
            <Skeleton className="h-7 w-32 rounded-control" />
          </div>
          <div className="grid grid-cols-2 gap-4 [@media(max-width:820px)]:grid-cols-1">
            <ChartSkeleton title="Memory usage" />
            <ChartSkeleton title="Traffic" />
          </div>
        </section>

        <Card className="flex flex-wrap items-center justify-between gap-3 px-4 py-3">
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5">
            <Skeleton className="size-2 shrink-0 rounded-full" />
            <Skeleton className="h-3.5 w-32" />
            <Skeleton className="h-3 w-44 max-w-full" />
          </div>
          <Skeleton className="h-7 w-24 rounded-control" />
        </Card>

        {showActivity ? <RecentActivitySkeleton /> : null}
      </Status>
    </PageStack>
  );
}
