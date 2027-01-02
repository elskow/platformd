import { Link } from "@tanstack/react-router";
import { CircleNotch, Database, HardDrive, SlidersHorizontal } from "@phosphor-icons/react";

import type { BackupRow } from "@/api/client";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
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

const BACKUP_SKELETON_ROWS = [
  { app: "w-24", schedule: "w-16", volume: "w-20", retention: "w-28" },
  { app: "w-20", schedule: "w-14", volume: "w-28", retention: "w-24" },
  { app: "w-28", schedule: "w-16", volume: "w-24", retention: "w-28" },
] as const;

export function BackupsSkeleton() {
  return (
    <Card
      className="flex min-h-0 flex-col overflow-hidden"
      role="status"
      aria-busy="true"
      aria-label="Loading backups"
    >
      <span className="sr-only">Loading backups</span>
      <div className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2/50 px-4 py-2.5">
        <div className="flex items-center gap-2">
          <h2 className="m-0 text-[13px] font-semibold tracking-[-0.01em] text-fg">
            Backup plans
          </h2>
          <Skeleton className="h-5 w-6 rounded-full" />
        </div>
        <Skeleton className="h-3 w-36" />
      </div>

      <div
        aria-hidden="true"
        className={`${BACKUP_GRID_ADMIN} shrink-0 border-b border-border bg-surface-2/30 px-4 py-2 text-[11px] font-medium uppercase tracking-[0.05em] text-faint [@media(max-width:820px)]:hidden`}
      >
        <span>App</span>
        <span>Volumes</span>
        <span>Retention</span>
        <span className="text-right">Actions</span>
      </div>

      <ul className="m-0 list-none divide-y divide-border p-0">
        {BACKUP_SKELETON_ROWS.map((item, index) => (
          <li key={index} className="px-4 py-3">
            <div className={BACKUP_GRID_ADMIN}>
              <div className="flex min-w-0 flex-wrap items-center gap-2">
                <Skeleton className={`h-3.5 ${item.app}`} />
                <Skeleton className={`h-3 ${item.schedule}`} />
              </div>

              <div className="flex min-w-0 items-center gap-1.5 [@media(max-width:820px)]:col-span-2 [@media(max-width:820px)]:row-start-2">
                <Skeleton className="size-3.5 shrink-0" />
                <Skeleton className={`h-3 ${item.volume}`} />
              </div>

              <div className="[@media(max-width:820px)]:col-start-2 [@media(max-width:820px)]:row-start-1 [@media(max-width:820px)]:justify-self-end">
                <Skeleton className={`h-3 ${item.retention}`} />
              </div>

              <div className="flex items-center justify-end gap-1.5 [@media(max-width:820px)]:col-span-2 [@media(max-width:820px)]:row-start-3 [@media(max-width:820px)]:justify-end [@media(max-width:820px)]:pt-1">
                <Skeleton className="h-7 w-20 rounded-control" />
                <Skeleton className="h-7 w-24 rounded-control" />
              </div>
            </div>
          </li>
        ))}
      </ul>
    </Card>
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
    <li role="row" className="px-4 py-3 transition-colors duration-150 ease-quiet hover:bg-surface-2/40">
      <div className={grid}>
        <div role="cell" className="min-w-0">
          <div className="flex flex-wrap items-baseline gap-x-2 gap-y-0.5">
            <Link
              to="/apps/$name"
              params={{ name: row.workload }}
              className="truncate font-mono text-[13px] font-medium text-fg no-underline hover:underline"
            >
              {row.workload}
            </Link>
            <span className="shrink-0 font-mono text-[12px] tabular-nums text-faint">
              {formatHour(row.hour)} daily
            </span>
          </div>
        </div>

        <div role="cell" className="flex min-w-0 items-center gap-1.5 [@media(max-width:820px)]:col-span-2 [@media(max-width:820px)]:row-start-2">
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

        <div role="cell" className="flex flex-wrap items-baseline gap-x-1.5 gap-y-0.5 font-mono text-[12px] tabular-nums [@media(max-width:820px)]:col-start-2 [@media(max-width:820px)]:row-start-1 [@media(max-width:820px)]:justify-self-end">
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
          <div role="cell" className="flex items-center justify-end gap-1 whitespace-nowrap [@media(max-width:820px)]:col-span-2 [@media(max-width:820px)]:row-start-3 [@media(max-width:820px)]:justify-end [@media(max-width:820px)]:pt-1">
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
