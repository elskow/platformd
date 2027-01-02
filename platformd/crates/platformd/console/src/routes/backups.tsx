import { Link } from "@tanstack/react-router";
import { useMemo, useState } from "react";
import { Archive, ArrowRight } from "@phosphor-icons/react";

import { ApiError } from "../api/client";
import type { BackupRow } from "../api/client";
import { useBackups, useBackupNow, useSession } from "../api/hooks";
import {
  BACKUP_GRID_ADMIN,
  BACKUP_GRID_READONLY,
  BackupPlanRow,
  BackupsSkeleton,
  formatBackupSince,
} from "@/components/backups/BackupPlanRow";
import { EmptyState, PageHead, PageStack, PageSub, RetryEmpty } from "@/components/page";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { NoMatchesState, SearchInput, SegmentedFilter } from "@/components/ui/filter-bar";
import { useToast } from "@/components/ui/toast";
import { errorMessage } from "@/lib/errors";

type BackupFilter = "all" | "ran" | "never";

function formatHour(hour: number): string {
  return `${String(hour).padStart(2, "0")}:00`;
}

export function BackupsPage() {
  const session = useSession();
  const backups = useBackups();
  const run = useBackupNow();
  const toast = useToast();
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<BackupFilter>("all");

  const canOperate = session.data?.can_operate ?? false;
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

  const summary = useMemo(() => {
    const totalArchives = rows.reduce((sum, row) => sum + row.archives, 0);
    const latestRun = rows.reduce<number | null>((latest, row) => {
      if (row.last_run === null) return latest;
      return latest === null ? row.last_run : Math.max(latest, row.last_run);
    }, null);
    return [
      `${totalArchives} ${totalArchives === 1 ? "archive" : "archives"}`,
      latestRun !== null ? `latest ${formatBackupSince(latestRun)}` : "none run yet",
    ].join(" · ");
  }, [rows]);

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

  const filters = useMemo(
    () => [
      { id: "all" as const, label: "All", count: counts.all },
      { id: "ran" as const, label: "Backed up", count: counts.ran },
      { id: "never" as const, label: "Never run", count: counts.never },
    ],
    [counts],
  );

  const isFiltering = query.trim() !== "" || filter !== "all";
  const showToolbar = rows.length > 4 || isFiltering;
  const grid = canOperate ? BACKUP_GRID_ADMIN : BACKUP_GRID_READONLY;

  return (
    <PageStack viewportFit>
      <PageHead className="shrink-0">
        <div>
          <h1>Backups</h1>
          <PageSub>
            Automatic volume archives. Each app keeps its own daily schedule and retention policy.
          </PageSub>
        </div>
      </PageHead>

      {backups.isPending ? (
        <BackupsSkeleton />
      ) : backups.isError ? (
        <RetryEmpty
          message={
            backups.error instanceof ApiError ? backups.error.message : "Could not load backup plans."
          }
          onRetry={() => void backups.refetch()}
        />
      ) : rows.length === 0 ? (
        <EmptyState
          title="No backup plans"
          icon={<Archive aria-hidden="true" className="size-6" />}
          hint="Enable a daily backup schedule on any stateful app's Edit page. Once scheduled, automatic and on-demand snapshots appear here."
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
          {showToolbar ? (
            <div className="flex shrink-0 flex-wrap items-center justify-between gap-3">
              <SearchInput
                value={query}
                onValueChange={setQuery}
                placeholder="Filter apps or volumes…"
                ariaLabel="Filter apps or volumes"
              />
              <SegmentedFilter
                ariaLabel="Filter by run status"
                mobileSelectLabel="Status"
                options={filters}
                value={filter}
                onValueChange={setFilter}
              />
            </div>
          ) : null}

          {filteredRows.length === 0 ? (
            <NoMatchesState
              title="No matching backup plans"
              hint="Try adjusting your search query or status filter."
              onClear={
                isFiltering
                  ? () => {
                      setQuery("");
                      setFilter("all");
                    }
                  : undefined
              }
            />
          ) : (
            <Card className="flex min-h-0 flex-col overflow-hidden" role="table" aria-label="Backup plans">
              <div className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2/50 px-4 py-2.5">
                <div className="flex items-center gap-2">
                  <h2 className="m-0 text-[13px] font-semibold tracking-[-0.01em] text-fg">
                    Backup plans
                  </h2>
                  <Badge variant="neutral" className="bg-surface font-mono tabular-nums">
                    {filteredRows.length}
                  </Badge>
                </div>
                <span className="font-mono text-[12px] text-faint">
                  {isFiltering ? `Showing ${filteredRows.length} of ${rows.length}` : summary}
                </span>
              </div>

              <div role="rowgroup" className="shrink-0">
                <div
                  role="row"
                  className={`${grid} border-b border-border bg-surface-2/30 px-4 py-2 text-[11px] font-medium uppercase tracking-[0.05em] text-faint [@media(max-width:820px)]:hidden`}
                >
                  <span role="columnheader">App</span>
                  <span role="columnheader">Volumes</span>
                  <span role="columnheader">Retention</span>
                  {canOperate ? <span role="columnheader" className="text-right">Actions</span> : null}
                </div>
              </div>

              <ul
                role="rowgroup"
                className="sheet-scroll m-0 min-h-0 flex-1 list-none divide-y divide-border overflow-y-auto p-0"
              >
                {filteredRows.map((row) => (
                  <BackupPlanRow
                    key={row.workload}
                    row={row}
                    canOperate={canOperate}
                    isRunning={runningWorkload === row.workload}
                    isAnyRunning={run.isPending}
                    onRun={() =>
                      run.mutate(row.workload, {
                        onSuccess: (result) => toast.success(result.notice),
                        onError: (error) =>
                          toast.error(errorMessage(error, `Could not back up ${row.workload}.`)),
                      })
                    }
                  />
                ))}
              </ul>
            </Card>
          )}
        </>
      )}
    </PageStack>
  );
}
