import { Link } from "@tanstack/react-router";
import { ArrowRight } from "lucide-react";

import { useAudit, useSession } from "../api/hooks";
import { isoTime, timeAgo } from "../lib/time";
import { RecentActivitySkeleton } from "./recent-activity-skeleton";
import { StatusDot } from "./status-dot";
import { Button } from "./ui/button";

const MAX_ENTRIES = 5;

export function RecentActivity() {
  const session = useSession();
  const isOwner = session.data?.role === "owner";
  const audit = useAudit(isOwner);
  const entries = (audit.data?.entries ?? []).slice(0, MAX_ENTRIES);

  if (!isOwner) return null;

  if (audit.isPending) return <RecentActivitySkeleton />;

  if (!audit.data || entries.length === 0) return null;

  return (
    <section aria-label="Recent activity">
      <div className="mb-2.5 flex items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <h2 className="m-0 text-[13px] font-medium tracking-[-0.01em] text-fg">Recent activity</h2>
          <span className="inline-flex h-4.5 min-w-4.5 items-center justify-center rounded-full border border-border bg-surface-2 px-1.5 font-mono text-[11px] tabular-nums text-muted">
            {entries.length}
          </span>
        </div>
        <Button variant="ghost" size="sm" className="h-7 gap-1 px-2 text-[12px] text-muted hover:text-fg" asChild>
          <Link to="/admin/audit">
            View all
            <ArrowRight className="size-3.5" aria-hidden="true" />
          </Link>
        </Button>
      </div>

      <div className="overflow-hidden rounded-lg border border-border bg-bg">
        <ul className="m-0 list-none divide-y divide-border p-0">
          {entries.map((entry, index) => (
            <li
              key={`${entry.at}-${entry.actor}-${entry.action}-${index}`}
              className="flex items-center justify-between gap-3 px-4 py-2.5 transition-colors duration-120 ease-quiet hover:bg-surface-2/40"
            >
              <div className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1">
                <span
                  className="grid h-5 w-5 shrink-0 place-items-center rounded-full bg-surface-3 text-[11px] font-semibold text-fg-2"
                  aria-hidden="true"
                >
                  {entry.actor.slice(0, 1).toUpperCase()}
                </span>
                <span className="shrink-0 text-[12.5px] font-medium text-fg">{entry.actor}</span>
                {entry.failed ? (
                  <StatusDot lifecycle="failed">
                    <span className="text-[12.5px] text-red">{entry.action}</span>
                  </StatusDot>
                ) : (
                  <span className="shrink-0 text-[12.5px] text-muted">{entry.action}</span>
                )}
                {entry.subject ? (
                  <span className="max-w-full truncate rounded-control border border-border bg-surface-2/60 px-1.5 py-px font-mono text-[12px] text-fg-2">
                    {entry.subject}
                  </span>
                ) : null}
              </div>

              <time
                dateTime={isoTime(entry.at)}
                title={isoTime(entry.at)}
                className="shrink-0 font-mono text-[11px] tabular-nums text-faint"
              >
                {timeAgo(entry.at)}
              </time>
            </li>
          ))}
        </ul>
      </div>
    </section>
  );
}
