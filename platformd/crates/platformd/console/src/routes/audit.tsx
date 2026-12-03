import { useMemo, useState } from "react";
import { AlertCircle, Clock, ScrollText, Search, X } from "lucide-react";

import { useAudit } from "../api/hooks";
import { ApiError } from "../api/client";
import { StatusDot } from "@/components/status-dot";
import { isoTime, timeAgo } from "@/lib/time";
import { EmptyState, PageHead, PageSub, RetryEmpty } from "@/components/page";
import { Button } from "@/components/ui/button";

type AuditFilter = "all" | "succeeded" | "failed";

function AuditSkeleton() {
  return (
    <div className="flex flex-col gap-6" aria-busy="true" aria-label="Loading the audit log">
      <div className="grid grid-cols-3 gap-px overflow-hidden rounded-lg border border-border bg-border [@media(max-width:820px)]:grid-cols-1">
        {[0, 1, 2].map((index) => (
          <div key={index} className="bg-bg p-4">
            <div className="h-3 w-24 animate-pulse rounded bg-surface-2" />
            <div className="mt-3 h-6 w-16 animate-pulse rounded bg-surface-2" />
            <div className="mt-2 h-3 w-32 animate-pulse rounded bg-surface-2" />
          </div>
        ))}
      </div>

      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="h-8 min-w-55 flex-1 animate-pulse rounded-control bg-surface-2" />
        <div className="h-8 w-56 animate-pulse rounded-control bg-surface-2" />
      </div>

      <div className="overflow-hidden rounded-lg border border-border bg-bg">
        <div className="border-b border-border bg-surface-2/40 px-4 py-3">
          <div className="h-3.5 w-28 animate-pulse rounded bg-surface-2" />
        </div>
        <div className="divide-y divide-border">
          {[0, 1, 2, 3, 4, 5].map((index) => (
            <div key={index} className="flex items-center justify-between gap-4 px-4 py-3.5">
              <div className="flex items-center gap-3">
                <div className="size-6 animate-pulse rounded-full bg-surface-2" />
                <div className="h-3.5 w-20 animate-pulse rounded bg-surface-2" />
                <div className="h-3.5 w-28 animate-pulse rounded bg-surface-2" />
                <div className="h-5 w-24 animate-pulse rounded bg-surface-2" />
              </div>
              <div className="h-3 w-12 animate-pulse rounded bg-surface-2" />
            </div>
          ))}
        </div>
      </div>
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

  const filters: { id: AuditFilter; label: string; count: number }[] = [
    { id: "all", label: "All", count: stats.total },
    { id: "succeeded", label: "Succeeded", count: stats.succeeded },
    { id: "failed", label: "Failed", count: stats.failed },
  ];

  const cell =
    "flex min-w-0 flex-col justify-between bg-bg p-4 transition-colors duration-[120ms] ease-quiet hover:bg-surface-2/40";
  const labelRow = "flex items-center justify-between gap-2 text-[11.5px] font-medium text-muted";
  const value = "mt-2 text-[22px] font-semibold leading-none tracking-[-0.03em] tabular-nums text-fg";
  const meta = "mt-1.5 truncate text-[11.5px] text-muted";

  return (
    <div className="flex flex-col gap-6">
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
          icon={<ScrollText aria-hidden="true" className="size-6" />}
          hint="Changes to apps, users, and registries appear here automatically."
        />
      ) : (
        <>
          <div className="grid grid-cols-3 gap-px overflow-hidden rounded-lg border border-border bg-border [@media(max-width:820px)]:grid-cols-1">
            <div className={cell}>
              <div>
                <div className={labelRow}>
                  <span>Events retained</span>
                  <ScrollText className="size-3.5 text-faint" aria-hidden="true" />
                </div>
                <div className={value}>{stats.total}</div>
              </div>
              <div className={meta}>
                {stats.actors} {stats.actors === 1 ? "actor" : "actors"} recorded
              </div>
            </div>

            <div className={cell}>
              <div>
                <div className={labelRow}>
                  <span>Failures</span>
                  <AlertCircle
                    className={`size-3.5 ${stats.failed > 0 ? "text-red" : "text-faint"}`}
                    aria-hidden="true"
                  />
                </div>
                <div className={`${value} ${stats.failed > 0 ? "text-red" : ""}`}>{stats.failed}</div>
              </div>
              <div className={meta}>
                {stats.failed > 0
                  ? `${stats.succeeded} succeeded · ${stats.failed} failed`
                  : "All recorded actions succeeded"}
              </div>
            </div>

            <div className={cell}>
              <div>
                <div className={labelRow}>
                  <span>Latest event</span>
                  <Clock className="size-3.5 text-faint" aria-hidden="true" />
                </div>
                <div className={value}>{stats.latest ? timeAgo(stats.latest.at) : "None"}</div>
              </div>
              <div className={meta}>
                {stats.latest ? `${stats.latest.actor} · ${stats.latest.action}` : "No activity recorded"}
              </div>
            </div>
          </div>

          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="relative min-w-55 flex-1">
              <Search
                className="pointer-events-none absolute left-3 top-1/2 size-3.5 -translate-y-1/2 text-faint"
                aria-hidden="true"
              />
              <input
                id="audit-query"
                type="search"
                value={query}
                onChange={(event) => setQuery(event.target.value)}
                placeholder="Filter by actor, action, subject, or detail..."
                aria-label="Filter by actor, action, subject, or detail"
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
              aria-label="Filter by outcome"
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

          {entries.length === 0 ? (
            <div className="flex flex-col items-center justify-center rounded-lg border border-dashed border-border bg-bg px-6 py-12 text-center">
              <p className="m-0 text-[13px] font-medium text-fg">No matching events</p>
              <p className="m-0 mt-1 text-[12px] text-muted">Try adjusting your search query or outcome filter.</p>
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
                  <h2 className="m-0 text-[13px] font-medium tracking-[-0.01em] text-fg">Events</h2>
                  <span className="inline-flex h-4.5 min-w-4.5 items-center justify-center rounded-full border border-border bg-bg px-1.5 font-mono text-[10.5px] tabular-nums text-muted">
                    {entries.length}
                  </span>
                </div>
                <span className="font-mono text-[11px] text-faint">
                  {isFiltering ? `Showing ${entries.length} of ${stats.total}` : "Newest first"}
                </span>
              </div>

              <ul className="m-0 list-none divide-y divide-border p-0">
                {entries.map((entry, index) => (
                  <li
                    key={`${entry.at}-${entry.actor}-${entry.action}-${entry.subject ?? ""}-${index}`}
                    className={`px-4 py-3 transition-colors duration-120 ease-quiet hover:bg-surface-2/40 ${
                      entry.failed ? "bg-[color-mix(in_srgb,var(--color-red)_3%,transparent)]" : ""
                    }`}
                  >
                    <div className="flex items-start justify-between gap-4">
                      <div className="flex min-w-0 items-start gap-3">
                        <span
                          className="mt-0.5 grid size-6 shrink-0 place-items-center rounded-full bg-surface-3 text-[10.5px] font-semibold text-fg-2"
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
                              <span className="max-w-full truncate rounded-control border border-border bg-surface-2/60 px-1.5 py-px font-mono text-[11.5px] text-fg-2">
                                {entry.subject}
                              </span>
                            ) : null}
                          </div>

                          {entry.detail ? (
                            <p
                              className={`m-0 mt-1 wrap-break-words text-[12px] ${
                                entry.failed ? "text-red/90" : "text-muted"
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
            </section>
          )}
        </>
      )}
    </div>
  );
}
