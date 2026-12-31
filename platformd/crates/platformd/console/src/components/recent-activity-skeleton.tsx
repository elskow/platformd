import { Card } from "@/components/ui/card";
import { Skeleton } from "@/components/ui/skeleton";

const ACTIVITY_ROWS = [
  { actor: "w-14", action: "w-24", subject: "w-28" },
  { actor: "w-16", action: "w-20", subject: "w-20" },
  { actor: "w-14", action: "w-28", subject: "w-24" },
  { actor: "w-18", action: "w-20", subject: "w-32" },
  { actor: "w-14", action: "w-24", subject: "w-16" },
] as const;

export function RecentActivitySkeleton() {
  return (
    <section role="status" aria-busy="true" aria-label="Loading recent activity">
      <span className="sr-only">Loading recent activity</span>
      <div className="mb-3 flex items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <h2 className="m-0 text-[14px] font-semibold tracking-[-0.015em] text-fg">Recent activity</h2>
          <Skeleton className="h-5 w-6 rounded-full" />
        </div>
        <Skeleton className="h-7 w-20 rounded-control" />
      </div>

      <Card className="overflow-hidden">
        <ul className="m-0 list-none divide-y divide-border p-0">
          {ACTIVITY_ROWS.map((row, index) => (
            <li key={index} className="flex items-center justify-between gap-3 px-4 py-3">
              <div className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1">
                <Skeleton className="size-5 shrink-0 rounded-full" />
                <Skeleton className={`h-3.5 ${row.actor}`} />
                <Skeleton className={`h-3.5 ${row.action}`} />
                <Skeleton className={`h-3 ${row.subject}`} />
              </div>
              <Skeleton className="h-3 w-12 shrink-0" />
            </li>
          ))}
        </ul>
      </Card>
    </section>
  );
}
