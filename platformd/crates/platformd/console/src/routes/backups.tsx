import { Link } from "@tanstack/react-router";
import { useMemo, useState } from "react";
import { Archive, ArrowRight, Clock, DatabaseBackup, HardDrive, History, LoaderCircle, Search, X } from "lucide-react";

import { ApiError } from "../api/client";
import type { BackupRow } from "../api/client";
import { useBackups, useBackupNow, useSession } from "../api/hooks";
import { Notice } from "@/components/notice";
import { EmptyState, PageHead, PageSub, RetryEmpty } from "@/components/page";
import { Button } from "@/components/ui/button";

type BackupFilter = "all" | "ran" | "never";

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

function BackupsSkeleton() {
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

function BackupStats({ rows }: { rows: BackupRow[] }) {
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
  const labelRow = "flex items-center justify-between gap-2 text-[11.5px] font-medium text-muted";
  const value = "mt-2 text-[22px] font-semibold leading-none tracking-[-0.03em] tabular-nums text-fg";
  const meta = "mt-1.5 truncate text-[11.5px] text-muted";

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

function BackupPlanRow({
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
            <span className="inline-flex items-center gap-1 rounded-control border border-border bg-surface-2/60 px-1.5 py-px font-mono text-[10.5px] tabular-nums text-muted">
              <Clock className="size-2.5 text-faint" aria-hidden="true" />
              {formatHour(row.hour)} daily
            </span>
          </div>
        </div>

        <div className="flex min-w-0 flex-wrap items-center gap-1.5">
          {row.volumes.length === 0 ? (
            <span className="font-mono text-[11.5px] text-faint">No volumes</span>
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

        <div className="flex flex-wrap items-center gap-x-3 gap-y-1 font-mono text-[11.5px] tabular-nums [@media(max-width:820px)]:justify-between">
          <span className="inline-flex items-center rounded-full border border-border bg-bg px-2 py-0.5 text-[10.5px] text-fg-2">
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
          <div className="flex items-center justify-end [@media(max-width:820px)]:justify-start [@media(max-width:820px)]:border-t [@media(max-width:820px)]:border-border/60 [@media(max-width:820px)]:pt-2">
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

export function BackupsPage() {
  const session = useSession();
  const backups = useBackups();
  const run = useBackupNow();
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<BackupFilter>("all");

  const canOperate = session.data?.can_operate ?? false;
  const error = run.error instanceof ApiError ? run.error : null;
  const notice = run.data?.notice ?? null;
  const rows: BackupRow[] = backups.data?.rows ?? [];
  const runningWorkload = run.isPending ? run.variables : null;

  const counts = useMemo(
    () => ({
      all: rows.length,
      ran: rows.filter((row) => row.last_run !== null).length,
      never: rows.filter((row) => row.last_run === null).length,
    }),
    [rows],
  );

  const filteredRows = useMemo(() => {
    const q = query.trim().toLowerCase();
    return rows.filter((row) => {
      if (filter === "ran" && row.last_run === null) return false;
      if (filter === "never" && row.last_run !== null) return false;
      if (!q) return true;
      const hay = `${row.workload} ${row.volumes.join(" ")} ${formatHour(row.hour)}`.toLowerCase();
      return hay.includes(q);
    });
  }, [rows, query, filter]);

  const filters: { id: BackupFilter; label: string; count: number }[] = [
    { id: "all", label: "All", count: counts.all },
    { id: "ran", label: "Backed up", count: counts.ran },
    { id: "never", label: "Never run", count: counts.never },
  ];

  const isFiltering = query.trim() !== "" || filter !== "all";

  return (
    <div className="flex flex-col gap-6">
      <PageHead>
        <div>
          <h1>Backups</h1>
          <PageSub>Automatic volume archives. Each app keeps its own daily schedule and retention policy.</PageSub>
        </div>
      </PageHead>

      <div id="toasts" aria-live="polite" className="flex flex-col gap-2 empty:hidden">
        {notice ? (
          <Notice tone="notice" onDismiss={() => run.reset()}>
            {notice}
          </Notice>
        ) : null}
        {error ? (
          <Notice tone="error" onDismiss={() => run.reset()}>
            {error.message}
          </Notice>
        ) : null}
      </div>

      {backups.isPending ? (
        <BackupsSkeleton />
      ) : backups.isError ? (
        <RetryEmpty
          message={backups.error instanceof ApiError ? backups.error.message : "Could not load backup plans."}
          onRetry={() => void backups.refetch()}
        />
      ) : rows.length === 0 ? (
        <EmptyState
          title="No backup plans"
          icon={<Archive aria-hidden="true" className="size-6" />}
          hint={
            <>
              Open an app and configure Hour + Keep in its Backups section. Once a plan exists, you can trigger manual
              snapshots here.
            </>
          }
          action={
            <Button variant="primary" asChild>
              <Link to="/apps">
                Open apps
                <ArrowRight aria-hidden="true" className="size-3.5" />
              </Link>
            </Button>
          }
        />
      ) : (
        <>
          <BackupStats rows={rows} />

          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="relative min-w-55 flex-1">
              <Search
                className="pointer-events-none absolute left-3 top-1/2 size-3.5 -translate-y-1/2 text-faint"
                aria-hidden="true"
              />
              <input
                type="search"
                value={query}
                onChange={(event) => setQuery(event.target.value)}
                placeholder="Filter apps or volumes..."
                aria-label="Filter apps or volumes"
                className="h-8 w-full rounded-control border border-border bg-bg pl-8 pr-8 text-[12.5px] text-fg placeholder:text-faint transition-colors duration-120 ease-quiet focus:border-fg-2/40 focus:outline-none"
              />
              {query ? (
                <button
                  type="button"
                  onClick={() => setQuery("")}
                  aria-label="Clear filter"
                  className="absolute right-2 top-1/2 grid size-5 -translate-y-1/2 place-items-center rounded text-faint hover:text-fg"
                >
                  <X className="size-3.5" aria-hidden="true" />
                </button>
              ) : null}
            </div>

            <div
              role="group"
              aria-label="Filter by run status"
              className="inline-flex items-center rounded-control border border-border bg-bg p-0.5"
            >
              {filters.map((item) => {
                const active = filter === item.id;
                return (
                  <button
                    key={item.id}
                    type="button"
                    onClick={() => setFilter(item.id)}
                    className={`inline-flex h-7 items-center gap-1.5 rounded-[calc(var(--radius-control)-2px)] px-2.5 text-[12px] font-medium transition-colors duration-120 ease-quiet ${
                      active ? "bg-surface-2 text-fg" : "text-muted hover:text-fg"
                    }`}
                  >
                    <span>{item.label}</span>
                    <span className="font-mono text-[10.5px] tabular-nums text-faint">{item.count}</span>
                  </button>
                );
              })}
            </div>
          </div>

          {filteredRows.length === 0 ? (
            <div className="flex flex-col items-center justify-center rounded-lg border border-dashed border-border bg-bg px-6 py-12 text-center">
              <p className="m-0 text-[13px] font-medium text-fg">No matching backup plans</p>
              <p className="m-0 mt-1 text-[12px] text-muted">Try adjusting your search query or status filter.</p>
              {isFiltering ? (
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  className="mt-3 border border-border"
                  onClick={() => {
                    setQuery("");
                    setFilter("all");
                  }}
                >
                  Clear filters
                </Button>
              ) : null}
            </div>
          ) : (
            <section className="overflow-hidden rounded-lg border border-border bg-bg">
              <div className="flex items-center justify-between gap-2 border-b border-border bg-surface-2/40 px-4 py-2.5">
                <div className="flex items-center gap-2">
                  <h2 className="m-0 text-[13px] font-medium tracking-[-0.01em] text-fg">Backup plans</h2>
                  <span className="inline-flex h-4.5 min-w-4.5 items-center justify-center rounded-full border border-border bg-bg px-1.5 font-mono text-[10.5px] tabular-nums text-muted">
                    {filteredRows.length}
                  </span>
                </div>
                <span className="font-mono text-[11px] text-faint">Daily schedule</span>
              </div>

              <ul className="m-0 list-none divide-y divide-border p-0">
                {filteredRows.map((row) => (
                  <BackupPlanRow
                    key={row.workload}
                    row={row}
                    canOperate={canOperate}
                    isRunning={runningWorkload === row.workload}
                    isAnyRunning={run.isPending}
                    onRun={() => run.mutate(row.workload)}
                  />
                ))}
              </ul>
            </section>
          )}
        </>
      )}
    </div>
  );
}
