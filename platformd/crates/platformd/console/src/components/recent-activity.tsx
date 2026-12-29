import { Link } from "@tanstack/react-router";
import { ArrowRight } from "@phosphor-icons/react";

import { useAudit, useSession } from "../api/hooks";
import { isoTime, timeAgo } from "../lib/time";
import { RecentActivitySkeleton } from "./recent-activity-skeleton";
import { StatusDot } from "./status-dot";
import { Badge } from "./ui/badge";
import { Button } from "./ui/button";
import { Card } from "./ui/card";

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
      <div className="mb-3 flex items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <h2 className="m-0 text-[13.5px] font-semibold tracking-[-0.015em] text-fg">Recent activity</h2>
          <Badge variant="neutral" className="font-mono tabular-nums">
            {entries.length}
          </Badge>
        </div>
        <Button variant="ghost" size="sm" asChild>
          <Link to="/admin/audit">
            View all
            <ArrowRight className="size-3.5" weight="bold" aria-hidden="true" />
          </Link>
        </Button>
      </div>

      <Card>
        <ul className="m-0 list-none divide-y divide-border p-0">
          {entries.map((entry, index) => (
            <li
              key={`${entry.at}-${entry.actor}-${entry.action}-${index}`}
              className="flex items-center justify-between gap-3 px-4 py-3 transition-colors duration-150 ease-quiet hover:bg-surface-2/50"
            >
              <div className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1">
                <span
                  className="grid size-5 shrink-0 place-items-center rounded-full bg-surface-3 text-[11px] font-semibold text-fg-2"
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
                  <span className="max-w-full truncate rounded-code border border-border bg-surface-2 px-1.5 py-px font-mono text-[12px] text-fg-2">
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
      </Card>
    </section>
  );
}
