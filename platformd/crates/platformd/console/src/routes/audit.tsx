import { useMemo, useState } from "react";
import { Scroll } from "@phosphor-icons/react";

import { useAudit } from "../api/hooks";
import { ApiError } from "../api/client";
import { StatusDot } from "@/components/status-dot";
import { isoTime, timeAgo } from "@/lib/time";
import { EmptyState, PageHead, PageStack, PageSub, RetryEmpty } from "@/components/page";
import { SkeletonToolbar } from "@/components/skeletons-collections";
import { Badge } from "@/components/ui/badge";
import { Card } from "@/components/ui/card";
import { NoMatchesState, SearchInput, SegmentedFilter } from "@/components/ui/filter-bar";
import { Skeleton } from "@/components/ui/skeleton";

type AuditFilter = "all" | "succeeded" | "failed";

const AUDIT_GRID =
  "grid min-w-0 grid-cols-[9.5rem_minmax(0,1fr)_5.5rem] items-start gap-x-4 gap-y-1 [@media(max-width:820px)]:grid-cols-[minmax(0,1fr)_auto]";

const AUDIT_SKELETON_ROWS = [
  { actor: "w-16", action: "w-24", subject: "w-28", detail: "w-44" },
  { actor: "w-14", action: "w-20", subject: "w-20", detail: null },
  { actor: "w-20", action: "w-28", subject: "w-16", detail: null },
  { actor: "w-16", action: "w-24", subject: "w-32", detail: "w-52" },
  { actor: "w-14", action: "w-16", subject: "w-24", detail: null },
  { actor: "w-18", action: "w-24", subject: "w-20", detail: null },
  { actor: "w-16", action: "w-20", subject: "w-28", detail: null },
  { actor: "w-14", action: "w-24", subject: "w-16", detail: null },
] as const;

function AuditSkeleton() {
  return (
    <div
      className="flex min-h-0 flex-1 flex-col gap-5 sm:gap-6"
      role="status"
      aria-busy="true"
      aria-label="Loading the audit log"
    >
      <span className="sr-only">Loading the audit log</span>
      <SkeletonToolbar className="shrink-0" />
      <Card className="flex min-h-0 flex-col overflow-hidden">
        <div className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2/50 px-4 py-2.5">
          <div className="flex items-center gap-2">
            <h2 className="m-0 text-[13px] font-semibold tracking-[-0.01em] text-fg">Events</h2>
            <Skeleton className="h-5 w-8 rounded-full" />
          </div>
          <Skeleton className="h-3 w-44" />
        </div>

        <div
          aria-hidden="true"
          className="grid shrink-0 grid-cols-[9.5rem_minmax(0,1fr)_5.5rem] items-center gap-x-4 border-b border-border bg-surface-2/30 px-4 py-2 text-[11px] font-medium uppercase tracking-[0.05em] text-faint [@media(max-width:820px)]:hidden"
        >
          <span>Actor</span>
          <span>Event</span>
          <span className="text-right">Time</span>
        </div>

        <ul className="m-0 list-none divide-y divide-border p-0">
          {AUDIT_SKELETON_ROWS.map((row, index) => (
            <li key={index} className="px-3.5 py-2.5 sm:px-4 sm:py-3">
              <div className={AUDIT_GRID}>
                <div className="flex min-w-0 items-center gap-2.5">
                  <Skeleton className="size-6 shrink-0 rounded-full" />
                  <Skeleton className={`h-3.5 ${row.actor}`} />
                </div>

                <div className="flex min-w-0 flex-col gap-1.5 [@media(max-width:820px)]:col-span-2 [@media(max-width:820px)]:row-start-2 [@media(max-width:820px)]:pl-8">
                  <div className="flex flex-wrap items-center gap-2">
                    <Skeleton className={`h-3.5 ${row.action}`} />
                    <Skeleton className={`h-3 ${row.subject}`} />
                  </div>
                  {row.detail ? <Skeleton className={`h-3 max-w-full ${row.detail}`} /> : null}
                </div>

                <div className="mt-0.5 flex justify-end">
                  <Skeleton className="h-3 w-12" />
                </div>
              </div>
            </li>
          ))}
        </ul>
      </Card>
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

  const summary = [
    stats.failed > 0 ? `${stats.failed} failed` : null,
    `${stats.actors} ${stats.actors === 1 ? "actor" : "actors"}`,
    stats.latest ? `latest ${timeAgo(stats.latest.at)}` : null,
  ]
    .filter(Boolean)
    .join(" · ");

  return (
    <PageStack viewportFit>
      <PageHead className="shrink-0">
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
          <div className="flex shrink-0 flex-wrap items-center justify-between gap-2.5 sm:gap-3">
            <SearchInput
              id="audit-query"
              className="w-full sm:w-auto sm:flex-1"
              value={query}
              onValueChange={setQuery}
              placeholder="Filter by actor, action, subject, or detail…"
              ariaLabel="Filter by actor, action, subject, or detail"
            />
            <SegmentedFilter
              ariaLabel="Filter by outcome"
              mobileSelectLabel="Outcome"
              options={filters}
              value={filter}
              onValueChange={setFilter}
              className="shrink-0"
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
            <Card className="flex min-h-0 flex-col overflow-hidden" role="table" aria-label="Audit log">
              <div className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2/50 px-4 py-2.5">
                <div className="flex items-center gap-2">
                  <h2 className="m-0 text-[13px] font-semibold tracking-[-0.01em] text-fg">Events</h2>
                  <Badge variant="neutral" className="bg-surface font-mono tabular-nums">
                    {entries.length}
                  </Badge>
                </div>
                <span className="font-mono text-[12px] text-faint">
                  {isFiltering ? `Showing ${entries.length} of ${stats.total}` : summary}
                </span>
              </div>

              <div role="rowgroup" className="shrink-0">
                <div
                  role="row"
                  className="grid grid-cols-[9.5rem_minmax(0,1fr)_5.5rem] items-center gap-x-4 border-b border-border bg-surface-2/30 px-4 py-2 text-[11px] font-medium uppercase tracking-[0.05em] text-faint [@media(max-width:820px)]:hidden"
                >
                  <span role="columnheader">Actor</span>
                  <span role="columnheader">Event</span>
                  <span role="columnheader" className="text-right">Time</span>
                </div>
              </div>

              <ul
                role="rowgroup"
                className="sheet-scroll m-0 min-h-0 flex-1 list-none divide-y divide-border overflow-y-auto p-0"
              >
                {entries.map((entry, index) => (
                  <li
                    key={`${entry.at}-${entry.actor}-${entry.action}-${entry.subject ?? ""}-${index}`}
                    role="row"
                    className={`px-3.5 py-2.5 transition-colors duration-150 ease-quiet hover:bg-surface-2/40 sm:px-4 sm:py-3 ${
                      entry.failed ? "bg-red-soft/40" : ""
                    }`}
                  >
                    <div className={AUDIT_GRID}>
                      <div role="cell" className="flex min-w-0 items-center gap-2.5">
                        <span
                          className="grid size-6 shrink-0 place-items-center rounded-full bg-surface-3 text-[11px] font-semibold text-fg-2"
                          aria-hidden="true"
                        >
                          {entry.actor.slice(0, 1).toUpperCase()}
                        </span>
                        <span className="truncate text-[13px] font-medium text-fg">{entry.actor}</span>
                      </div>

                      <div role="cell" className="min-w-0 [@media(max-width:820px)]:col-span-2 [@media(max-width:820px)]:row-start-2 [@media(max-width:820px)]:pl-8">
                        <div className="flex flex-wrap items-baseline gap-x-2 gap-y-0.5">
                          {entry.failed ? (
                            <StatusDot lifecycle="failed">
                              <span className="text-[13px] font-medium text-red">{entry.action}</span>
                            </StatusDot>
                          ) : (
                            <span className="text-[13px] text-fg-2">{entry.action}</span>
                          )}
                          {entry.subject ? (
                            <span className="max-w-full truncate font-mono text-[12px] text-muted">
                              {entry.subject}
                            </span>
                          ) : null}
                        </div>

                        {entry.detail ? (
                          <p
                            className={`m-0 mt-0.5 wrap-break-words text-[12px] ${
                              entry.failed ? "text-red" : "text-muted"
                            }`}
                          >
                            {entry.detail}
                          </p>
                        ) : null}
                      </div>

                      <time
                        role="cell"
                        dateTime={isoTime(entry.at)}
                        title={isoTime(entry.at)}
                        className="mt-0.5 shrink-0 text-right font-mono text-[12px] tabular-nums text-faint"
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
