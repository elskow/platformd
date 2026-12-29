import { useMemo, useState } from "react";
import { Clock, Scroll, WarningCircle } from "@phosphor-icons/react";

import { useAudit } from "../api/hooks";
import { ApiError } from "../api/client";
import { StatusDot } from "@/components/status-dot";
import { isoTime, timeAgo } from "@/lib/time";
import { EmptyState, PageHead, PageStack, PageSub, RetryEmpty } from "@/components/page";
import { SkeletonListCard, SkeletonStats, SkeletonToolbar } from "@/components/skeletons";
import { Badge } from "@/components/ui/badge";
import { Card } from "@/components/ui/card";
import { NoMatchesState, SearchInput, SegmentedFilter } from "@/components/ui/filter-bar";
import { Skeleton } from "@/components/ui/skeleton";
import { StatCell, StatStrip } from "@/components/ui/stat-strip";

type AuditFilter = "all" | "succeeded" | "failed";

function AuditSkeleton() {
  return (
    <div className="flex flex-col gap-6" role="status" aria-busy="true" aria-label="Loading the audit log">
      <span className="sr-only">Loading the audit log</span>
      <SkeletonStats />
      <SkeletonToolbar />
      <SkeletonListCard
        rows={6}
        row={() => (
          <>
            <div className="flex min-w-0 flex-wrap items-center gap-3">
              <Skeleton className="size-6 rounded-full" />
              <Skeleton className="h-3.5 w-20" />
              <Skeleton className="h-3.5 w-28" />
              <Skeleton className="h-5 w-24" />
            </div>
            <Skeleton className="h-3 w-12" />
          </>
        )}
      />
    </div>
  );
}

export function AuditPage() {
  const audit = useAudit();
  const [filter, setFilter] = useState<AuditFilter>("all");
  const [query, setQuery] = useState("");

  const allEntries = audit.data?.entries ?? [];

  const stats = useMemo(() => {
    const failed = allEntries.filter((entry) => entry.failed).length;
    const succeeded = allEntries.length - failed;
    const actors = new Set(allEntries.map((entry) => entry.actor)).size;
    return {
      total: allEntries.length,
      failed,
      succeeded,
      actors,
      latest: allEntries[0] ?? null,
    };
  }, [allEntries]);

  const entries = useMemo(() => {
    const needle = query.trim().toLowerCase();
    return allEntries.filter((entry) => {
      if (filter === "failed" && !entry.failed) return false;
      if (filter === "succeeded" && entry.failed) return false;
      if (!needle) return true;
      return (
        entry.actor.toLowerCase().includes(needle) ||
        entry.action.toLowerCase().includes(needle) ||
        (entry.subject ?? "").toLowerCase().includes(needle) ||
        (entry.detail ?? "").toLowerCase().includes(needle)
      );
    });
  }, [allEntries, filter, query]);

  const isFiltering = query.trim() !== "" || filter !== "all";

  const filters = useMemo(
    () => [
      { id: "all" as const, label: "All", count: stats.total },
      { id: "succeeded" as const, label: "Succeeded", count: stats.succeeded },
      { id: "failed" as const, label: "Failed", count: stats.failed },
    ],
    [stats],
  );

  return (
    <PageStack>
      <PageHead>
        <div>
          <h1>Audit log</h1>
          <PageSub>Every change made through this console, newest first.</PageSub>
        </div>
      </PageHead>

      {audit.isPending ? (
        <AuditSkeleton />
      ) : audit.isError ? (
        <RetryEmpty
          message={audit.error instanceof ApiError ? audit.error.message : "Could not load the audit log."}
          onRetry={() => void audit.refetch()}
        />
      ) : stats.total === 0 ? (
        <EmptyState
          title="Nothing recorded yet"
          icon={<Scroll aria-hidden="true" className="size-6" />}
          hint="Changes to apps, users, and registries appear here automatically."
        />
      ) : (
        <>
          <StatStrip cols={3}>
            <StatCell
              label="Events retained"
              icon={Scroll}
              value={stats.total}
              detail={`${stats.actors} ${stats.actors === 1 ? "actor" : "actors"} recorded`}
            />

            <StatCell
              label="Failures"
              icon={WarningCircle}
              tone={stats.failed > 0 ? "danger" : "default"}
              value={stats.failed}
              detail={
                stats.failed > 0
                  ? `${stats.succeeded} succeeded · ${stats.failed} failed`
                  : "All recorded actions succeeded"
              }
            />

            <StatCell
              label="Latest event"
              icon={Clock}
              value={stats.latest ? timeAgo(stats.latest.at) : "None"}
              detail={
                stats.latest ? `${stats.latest.actor} · ${stats.latest.action}` : "No activity recorded"
              }
            />
          </StatStrip>

          <div className="flex flex-wrap items-center justify-between gap-3">
            <SearchInput
              id="audit-query"
              value={query}
              onValueChange={setQuery}
              placeholder="Filter by actor, action, subject, or detail…"
              ariaLabel="Filter by actor, action, subject, or detail"
            />
            <SegmentedFilter
              ariaLabel="Filter by outcome"
              options={filters}
              value={filter}
              onValueChange={setFilter}
            />
          </div>

          {entries.length === 0 ? (
            <NoMatchesState
              title="No matching events"
              hint="Try adjusting your search query or outcome filter."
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
                  <h2 className="m-0 text-[13px] font-semibold tracking-[-0.01em] text-fg">Events</h2>
                  <Badge variant="neutral" className="bg-surface font-mono tabular-nums">
                    {entries.length}
                  </Badge>
                </div>
                <span className="font-mono text-[11px] text-faint">
                  {isFiltering ? `Showing ${entries.length} of ${stats.total}` : "Newest first"}
                </span>
              </div>

              <ul className="m-0 list-none divide-y divide-border p-0">
                {entries.map((entry, index) => (
                  <li
                    key={`${entry.at}-${entry.actor}-${entry.action}-${entry.subject ?? ""}-${index}`}
                    className={`px-4 py-3 transition-colors duration-150 ease-quiet hover:bg-surface-2/45 ${
                      entry.failed ? "bg-red-soft/50" : ""
                    }`}
                  >
                    <div className="flex items-start justify-between gap-4">
                      <div className="flex min-w-0 items-start gap-3">
                        <span
                          className="mt-0.5 grid size-6 shrink-0 place-items-center rounded-full bg-surface-3 text-[11px] font-semibold text-fg-2"
                          aria-hidden="true"
                        >
                          {entry.actor.slice(0, 1).toUpperCase()}
                        </span>

                        <div className="min-w-0">
                          <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
                            <span className="text-[12.5px] font-medium text-fg">{entry.actor}</span>
                            {entry.failed ? (
                              <StatusDot lifecycle="failed">
                                <span className="text-[12.5px] font-medium text-red">{entry.action}</span>
                              </StatusDot>
                            ) : (
                              <span className="text-[12.5px] text-muted">{entry.action}</span>
                            )}
                            {entry.subject ? (
                              <span className="max-w-full truncate rounded-code border border-border bg-surface-2 px-1.5 py-px font-mono text-[12px] text-fg-2">
                                {entry.subject}
                              </span>
                            ) : null}
                          </div>

                          {entry.detail ? (
                            <p
                              className={`m-0 mt-1 wrap-break-words text-[12px] ${
                                entry.failed ? "text-red" : "text-muted"
                              }`}
                            >
                              {entry.detail}
                            </p>
                          ) : null}
                        </div>
                      </div>

                      <time
                        dateTime={isoTime(entry.at)}
                        title={isoTime(entry.at)}
                        className="mt-0.5 shrink-0 font-mono text-[11px] tabular-nums text-faint"
                      >
                        {timeAgo(entry.at)}
                      </time>
                    </div>
                  </li>
                ))}
              </ul>
            </Card>
          )}
        </>
      )}
    </PageStack>
  );
}
