import { Link } from "@tanstack/react-router";
import { useMemo, useState } from "react";
import { Archive, ArrowRight, Search, X } from "lucide-react";

import { ApiError } from "../api/client";
import type { BackupRow } from "../api/client";
import { useBackups, useBackupNow, useSession } from "../api/hooks";
import { BackupPlanRow, BackupsSkeleton, BackupStats } from "@/components/backups/BackupPlanRow";
import { Notice } from "@/components/notice";
import { EmptyState, PageHead, PageSub, RetryEmpty } from "@/components/page";
import { Button } from "@/components/ui/button";

type BackupFilter = "all" | "ran" | "never";

function formatHour(hour: number): string {
  return `${String(hour).padStart(2, "0")}:00`;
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
              Enable a daily backup schedule on any stateful app&apos;s Edit page. Once scheduled, automatic and
              on-demand snapshots appear here.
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
                    <span className="font-mono text-[11px] tabular-nums text-faint">{item.count}</span>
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
                  <span className="inline-flex h-4.5 min-w-4.5 items-center justify-center rounded-full border border-border bg-bg px-1.5 font-mono text-[11px] tabular-nums text-muted">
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
