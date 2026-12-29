import { Link } from "@tanstack/react-router";
import { useMemo, useState } from "react";
import { Archive, ArrowRight } from "@phosphor-icons/react";

import { ApiError } from "../api/client";
import type { BackupRow } from "../api/client";
import { useBackups, useBackupNow, useSession } from "../api/hooks";
import { BackupPlanRow, BackupsSkeleton, BackupStats } from "@/components/backups/BackupPlanRow";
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

  return (
    <PageStack>
      <PageHead>
        <div>
          <h1>Backups</h1>
          <PageSub>Automatic volume archives. Each app keeps its own daily schedule and retention policy.</PageSub>
        </div>
      </PageHead>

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
          hint="Enable a daily backup schedule on any stateful app's Edit page. Once scheduled, automatic and on-demand snapshots appear here."
          action={
            <Button variant="primary" asChild>
              <Link to="/apps">
                Open apps
                <ArrowRight aria-hidden="true" weight="bold" className="size-3.5" />
              </Link>
            </Button>
          }
        />
      ) : (
        <>
          <BackupStats rows={rows} />

          <div className="flex flex-wrap items-center justify-between gap-3">
            <SearchInput
              value={query}
              onValueChange={setQuery}
              placeholder="Filter apps or volumes…"
              ariaLabel="Filter apps or volumes"
            />
            <SegmentedFilter
              ariaLabel="Filter by run status"
              options={filters}
              value={filter}
              onValueChange={setFilter}
            />
          </div>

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
            <Card>
              <div className="flex items-center justify-between gap-2 border-b border-border bg-surface-2/50 px-4 py-2.5">
                <div className="flex items-center gap-2">
                  <h2 className="m-0 text-[13px] font-semibold tracking-[-0.01em] text-fg">Backup plans</h2>
                  <Badge variant="neutral" className="bg-surface font-mono tabular-nums">
                    {filteredRows.length}
                  </Badge>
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
