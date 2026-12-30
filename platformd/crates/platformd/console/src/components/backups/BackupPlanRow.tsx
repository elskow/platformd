import { Link } from "@tanstack/react-router";
import {
  Archive,
  CircleNotch,
  Clock,
  ClockCounterClockwise,
  Database,
  HardDrive,
  SlidersHorizontal,
} from "@phosphor-icons/react";

import type { BackupRow } from "@/api/client";
import { SkeletonListCard, SkeletonStats, SkeletonToolbar } from "@/components/skeletons";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";
import { StatCell, StatStrip } from "@/components/ui/stat-strip";

function formatHour(hour: number): string {
  return `${String(hour).padStart(2, "0")}:00`;
}

function since(at: number): string {
  const seconds = Math.max(0, Math.floor(Date.now() / 1000) - at);
  if (seconds < 60) return "just now";
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes}m ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours}h ago`;
  return `${Math.floor(hours / 24)}d ago`;
}

export function BackupsSkeleton() {
  return (
    <div className="flex flex-col gap-6" role="status" aria-busy="true" aria-label="Loading backups">
      <span className="sr-only">Loading backups</span>
      <SkeletonStats />
      <SkeletonToolbar />
      <SkeletonListCard
        rows={3}
        row={() => (
          <>
            <div className="flex min-w-0 flex-wrap items-center gap-3">
              <Skeleton className="h-4 w-28" />
              <Skeleton className="h-5 w-20" />
              <Skeleton className="h-3.5 w-24" />
            </div>
            <Skeleton className="h-7 w-24" />
          </>
        )}
      />
    </div>
  );
}

export function BackupStats({ rows }: { rows: BackupRow[] }) {
  const totalArchives = rows.reduce((sum, row) => sum + row.archives, 0);
  const totalKeep = rows.reduce((sum, row) => sum + row.keep, 0);
  const totalVolumes = rows.reduce((sum, row) => sum + row.volumes.length, 0);
  const neverRun = rows.filter((row) => row.last_run === null).length;
  const latestRun = rows.reduce<number | null>((latest, row) => {
    if (row.last_run === null) return latest;
    return latest === null ? row.last_run : Math.max(latest, row.last_run);
  }, null);

  return (
    <StatStrip cols={3}>
      <StatCell
        label="Scheduled plans"
        icon={Clock}
        value={rows.length}
        detail={`${totalVolumes} ${totalVolumes === 1 ? "volume" : "volumes"} tracked`}
      />

      <StatCell
        label="Stored archives"
        icon={Archive}
        value={totalArchives}
        detail={`${totalKeep} max retained across plans`}
      />

      <StatCell
        label="Latest snapshot"
        icon={ClockCounterClockwise}
        value={latestRun === null ? "Never" : since(latestRun)}
        detail={
          neverRun > 0
            ? `${neverRun} ${neverRun === 1 ? "plan" : "plans"} not run yet`
            : "Every plan has at least one archive"
        }
      />
    </StatStrip>
  );
}

export function BackupPlanRow({
  row,
  canOperate,
  isRunning,
  isAnyRunning,
  onRun,
}: {
  row: BackupRow;
  canOperate: boolean;
  isRunning: boolean;
  isAnyRunning: boolean;
  onRun: () => void;
}) {
  const lastRunDate = row.last_run === null ? null : new Date(row.last_run * 1000);

  return (
    <li className="px-4 py-3 transition-colors duration-150 ease-quiet hover:bg-surface-2/50">
      <div className="grid grid-cols-[minmax(0,1.25fr)_minmax(0,1.15fr)_minmax(11rem,auto)_auto] items-center gap-x-4 gap-y-2.5 [@media(max-width:820px)]:flex [@media(max-width:820px)]:flex-col [@media(max-width:820px)]:items-stretch">
        <div className="min-w-0">
          <div className="flex flex-wrap items-center gap-2">
            <Link
              to="/apps/$name"
              params={{ name: row.workload }}
              className="truncate font-mono text-[13px] font-medium text-fg no-underline hover:underline"
            >
              {row.workload}
            </Link>
            <span className="inline-flex items-center gap-1 rounded-code border border-border bg-surface-2 px-1.5 py-px font-mono text-[11px] tabular-nums text-muted">
              <Clock className="size-3 text-faint" aria-hidden="true" />
              {formatHour(row.hour)} daily
            </span>
          </div>
        </div>

        <div className="flex min-w-0 flex-wrap items-center gap-1.5">
          {row.volumes.length === 0 ? (
            <span className="font-mono text-[12px] text-faint">No volumes</span>
          ) : (
            row.volumes.map((volume) => (
              <span
                key={volume}
                className="inline-flex max-w-full items-center gap-1 rounded-code border border-border bg-surface-2 px-1.5 py-px font-mono text-[11px] text-fg-2"
              >
                <HardDrive className="size-3 shrink-0 text-faint" aria-hidden="true" />
                <span className="truncate">{volume}</span>
              </span>
            ))
          )}
        </div>

        <div className="flex flex-wrap items-center gap-x-3 gap-y-1 font-mono text-[12px] tabular-nums [@media(max-width:820px)]:justify-between">
          <Badge variant="neutral" className="bg-bg font-mono text-fg-2">
            {row.archives} / {row.keep} kept
          </Badge>
          {lastRunDate ? (
            <time dateTime={lastRunDate.toISOString()} title={lastRunDate.toLocaleString()} className="text-muted">
              {since(row.last_run!)}
            </time>
          ) : (
            <span className="text-faint">Never run</span>
          )}
        </div>

        {canOperate ? (
          <div className="flex items-center justify-end gap-1.5 [@media(max-width:820px)]:justify-start [@media(max-width:820px)]:border-t [@media(max-width:820px)]:border-border [@media(max-width:820px)]:pt-2">
            <Button variant="ghost" size="sm" asChild>
              <Link to="/apps/$name/edit" params={{ name: row.workload }} hash="backups">
                <SlidersHorizontal aria-hidden="true" className="size-3.5" />
                Configure
              </Link>
            </Button>
            <Button
              type="button"
              variant="default"
              size="sm"
              disabled={isAnyRunning}
              onClick={onRun}
            >
              {isRunning ? (
                <CircleNotch aria-hidden="true" className="size-3.5 motion-safe:animate-spin" />
              ) : (
                <Database aria-hidden="true" className="size-3.5" />
              )}
              {isRunning ? "Backing up…" : "Back up now"}
            </Button>
          </div>
        ) : null}
      </div>
    </li>
  );
}
