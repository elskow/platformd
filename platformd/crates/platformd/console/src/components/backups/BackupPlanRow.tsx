import { Link } from "@tanstack/react-router";
import { CircleNotch, Database, HardDrive, SlidersHorizontal } from "@phosphor-icons/react";

import type { BackupRow } from "@/api/client";
import { SkeletonListCard } from "@/components/skeletons";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";

export const BACKUP_GRID_ADMIN =
  "grid min-w-0 grid-cols-[minmax(0,1.2fr)_minmax(0,1fr)_10.5rem_14.5rem] items-center gap-x-4 gap-y-2 [@media(max-width:820px)]:grid-cols-[minmax(0,1fr)_auto] [@media(max-width:820px)]:gap-x-3 [@media(max-width:820px)]:gap-y-1.5";

export const BACKUP_GRID_READONLY =
  "grid min-w-0 grid-cols-[minmax(0,1.2fr)_minmax(0,1fr)_10.5rem] items-center gap-x-4 gap-y-2 [@media(max-width:820px)]:grid-cols-[minmax(0,1fr)_auto] [@media(max-width:820px)]:gap-x-3 [@media(max-width:820px)]:gap-y-1.5";

function formatHour(hour: number): string {
  return `${String(hour).padStart(2, "0")}:00`;
}

export function formatBackupSince(at: number): string {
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
      <SkeletonListCard
        rows={3}
        row={() => (
          <>
            <div className="flex min-w-0 flex-wrap items-center gap-3">
              <Skeleton className="h-4 w-28" />
              <Skeleton className="h-3.5 w-20" />
              <Skeleton className="h-3.5 w-24" />
            </div>
            <Skeleton className="h-7 w-24" />
          </>
        )}
      />
    </div>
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
  const grid = canOperate ? BACKUP_GRID_ADMIN : BACKUP_GRID_READONLY;

  return (
    <li className="px-4 py-3 transition-colors duration-150 ease-quiet hover:bg-surface-2/40">
      <div className={grid}>
        <div className="min-w-0">
          <div className="flex flex-wrap items-baseline gap-x-2 gap-y-0.5">
            <Link
              to="/apps/$name"
              params={{ name: row.workload }}
              className="truncate font-mono text-[13px] font-medium text-fg no-underline hover:underline"
            >
              {row.workload}
            </Link>
            <span className="shrink-0 font-mono text-[11.5px] tabular-nums text-faint">
              {formatHour(row.hour)} daily
            </span>
          </div>
        </div>

        <div className="flex min-w-0 items-center gap-1.5 [@media(max-width:820px)]:col-span-2 [@media(max-width:820px)]:row-start-2">
          {row.volumes.length === 0 ? (
            <span className="font-mono text-[12px] text-faint">No volumes</span>
          ) : (
            <>
              <HardDrive className="size-3.5 shrink-0 text-faint" aria-hidden="true" />
              <span className="truncate font-mono text-[12px] text-fg-2">
                {row.volumes.join(", ")}
              </span>
            </>
          )}
        </div>

        <div className="flex flex-wrap items-baseline gap-x-1.5 gap-y-0.5 font-mono text-[12px] tabular-nums [@media(max-width:820px)]:col-start-2 [@media(max-width:820px)]:row-start-1 [@media(max-width:820px)]:justify-self-end">
          <span className="text-fg-2">
            {row.archives}/{row.keep} kept
          </span>
          <span className="text-faint" aria-hidden="true">
            ·
          </span>
          {lastRunDate ? (
            <time
              dateTime={lastRunDate.toISOString()}
              title={lastRunDate.toLocaleString()}
              className="text-faint"
            >
              {formatBackupSince(row.last_run!)}
            </time>
          ) : (
            <span className="text-faint">Never</span>
          )}
        </div>

        {canOperate ? (
          <div className="flex items-center justify-end gap-1 whitespace-nowrap [@media(max-width:820px)]:col-span-2 [@media(max-width:820px)]:row-start-3 [@media(max-width:820px)]:justify-end [@media(max-width:820px)]:pt-1">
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
