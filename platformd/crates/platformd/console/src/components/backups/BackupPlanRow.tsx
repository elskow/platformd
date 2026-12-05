import { Link } from "@tanstack/react-router";
import { Archive, Clock, DatabaseBackup, HardDrive, History, LoaderCircle, SlidersHorizontal } from "lucide-react";

import type { BackupRow } from "@/api/client";
import { Button } from "@/components/ui/button";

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
    <div className="flex flex-col gap-6" aria-busy="true" aria-label="Loading backups">
      <div className="grid grid-cols-3 gap-px overflow-hidden rounded-lg border border-border bg-border [@media(max-width:820px)]:grid-cols-1">
        {[0, 1, 2].map((index) => (
          <div key={index} className="bg-bg p-4">
            <div className="h-3 w-24 animate-pulse rounded bg-surface-2" />
            <div className="mt-3 h-6 w-16 animate-pulse rounded bg-surface-2" />
            <div className="mt-2 h-3 w-32 animate-pulse rounded bg-surface-2" />
          </div>
        ))}
      </div>
      <div className="overflow-hidden rounded-lg border border-border bg-bg">
        <div className="border-b border-border bg-surface-2/40 px-4 py-3">
          <div className="h-3.5 w-28 animate-pulse rounded bg-surface-2" />
        </div>
        <div className="divide-y divide-border">
          {[0, 1, 2].map((index) => (
            <div key={index} className="flex items-center justify-between gap-4 px-4 py-3.5">
              <div className="flex items-center gap-3">
                <div className="h-4 w-28 animate-pulse rounded bg-surface-2" />
                <div className="h-5 w-20 animate-pulse rounded bg-surface-2" />
              </div>
              <div className="h-7 w-24 animate-pulse rounded bg-surface-2" />
            </div>
          ))}
        </div>
      </div>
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

  const cell =
    "flex min-w-0 flex-col justify-between bg-bg p-4 transition-colors duration-[120ms] ease-quiet hover:bg-surface-2/40";
  const labelRow = "flex items-center justify-between gap-2 text-[12px] font-medium text-muted";
  const value = "mt-2 text-[22px] font-semibold leading-none tracking-[-0.03em] tabular-nums text-fg";
  const meta = "mt-1.5 truncate text-[12px] text-muted";

  return (
    <div className="grid grid-cols-3 gap-px overflow-hidden rounded-lg border border-border bg-border [@media(max-width:820px)]:grid-cols-1">
      <div className={cell}>
        <div>
          <div className={labelRow}>
            <span>Scheduled plans</span>
            <Clock className="size-3.5 text-faint" aria-hidden="true" />
          </div>
          <div className={value}>{rows.length}</div>
        </div>
        <div className={meta}>
          {totalVolumes} {totalVolumes === 1 ? "volume" : "volumes"} tracked
        </div>
      </div>

      <div className={cell}>
        <div>
          <div className={labelRow}>
            <span>Stored archives</span>
            <Archive className="size-3.5 text-faint" aria-hidden="true" />
          </div>
          <div className={value}>{totalArchives}</div>
        </div>
        <div className={meta}>{totalKeep} max retained across plans</div>
      </div>

      <div className={cell}>
        <div>
          <div className={labelRow}>
            <span>Latest snapshot</span>
            <History className="size-3.5 text-faint" aria-hidden="true" />
          </div>
          <div className={value}>{latestRun === null ? "Never" : since(latestRun)}</div>
        </div>
        <div className={meta}>
          {neverRun > 0
            ? `${neverRun} ${neverRun === 1 ? "plan" : "plans"} not run yet`
            : "Every plan has at least one archive"}
        </div>
      </div>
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

  return (
    <li className="px-4 py-3 transition-colors duration-120 ease-quiet hover:bg-surface-2/40">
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
            <span className="inline-flex items-center gap-1 rounded-control border border-border bg-surface-2/60 px-1.5 py-px font-mono text-[11px] tabular-nums text-muted">
              <Clock className="size-2.5 text-faint" aria-hidden="true" />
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
                className="inline-flex max-w-full items-center gap-1 rounded-control border border-border bg-surface-2/60 px-1.5 py-px font-mono text-[11px] text-fg-2"
              >
                <HardDrive className="size-3 shrink-0 text-faint" aria-hidden="true" />
                <span className="truncate">{volume}</span>
              </span>
            ))
          )}
        </div>

        <div className="flex flex-wrap items-center gap-x-3 gap-y-1 font-mono text-[12px] tabular-nums [@media(max-width:820px)]:justify-between">
          <span className="inline-flex items-center rounded-full border border-border bg-bg px-2 py-0.5 text-[11px] text-fg-2">
            {row.archives} / {row.keep} kept
          </span>
          {lastRunDate ? (
            <time dateTime={lastRunDate.toISOString()} title={lastRunDate.toLocaleString()} className="text-muted">
              {since(row.last_run!)}
            </time>
          ) : (
            <span className="text-faint">Never run</span>
          )}
        </div>

        {canOperate ? (
          <div className="flex items-center justify-end gap-1.5 [@media(max-width:820px)]:justify-start [@media(max-width:820px)]:border-t [@media(max-width:820px)]:border-border/60 [@media(max-width:820px)]:pt-2">
            <Button variant="ghost" size="sm" className="h-7 gap-1.5 px-2 text-[12px] text-muted hover:text-fg" asChild>
              <Link to="/apps/$name/edit" params={{ name: row.workload }} hash="backups">
                <SlidersHorizontal aria-hidden="true" className="size-3.5" />
                Configure
              </Link>
            </Button>
            <Button
              type="button"
              variant="ghost"
              size="sm"
              className="h-7 gap-1.5 border border-border bg-bg px-2.5 text-[12px] text-fg-2 hover:text-fg"
              disabled={isAnyRunning}
              onClick={onRun}
            >
              {isRunning ? (
                <LoaderCircle aria-hidden="true" className="size-3.5 motion-safe:animate-spin" />
              ) : (
                <DatabaseBackup aria-hidden="true" className="size-3.5" />
              )}
              {isRunning ? "Backing up..." : "Back up now"}
            </Button>
          </div>
        ) : null}
      </div>
    </li>
  );
}
