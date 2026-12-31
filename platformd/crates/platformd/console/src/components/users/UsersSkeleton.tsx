import { ROW_GRID_ADMIN } from "@/components/users/row-grid";
import { Card } from "@/components/ui/card";
import { Skeleton } from "@/components/ui/skeleton";

const USER_ROWS = [
  { name: "w-24", status: "w-14" },
  { name: "w-20", status: "w-14" },
  { name: "w-28", status: "w-16" },
] as const;

export function UsersSkeleton() {
  return (
    <Card
      className="flex min-h-0 flex-col overflow-hidden"
      role="status"
      aria-busy="true"
      aria-label="Loading users"
    >
      <span className="sr-only">Loading users</span>
      <div className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2/50 px-4 py-2.5">
        <div className="flex items-center gap-2">
          <h2 className="m-0 text-[13px] font-semibold tracking-[-0.01em] text-fg">Accounts</h2>
          <Skeleton className="h-5 w-6 rounded-full" />
        </div>
        <Skeleton className="h-3 w-40" />
      </div>

      <div
        aria-hidden="true"
        className={`${ROW_GRID_ADMIN} shrink-0 border-b border-border bg-surface-2/30 px-4 py-2 text-[11px] font-medium uppercase tracking-[0.05em] text-faint [@media(max-width:1024px)]:hidden`}
      >
        <span>User</span>
        <span>Status</span>
        <span>Role</span>
        <span className="text-right">Actions</span>
      </div>

      <ul className="m-0 list-none divide-y divide-border p-0">
        {USER_ROWS.map((row, index) => (
          <li key={index} className="px-4 py-3">
            <div className={ROW_GRID_ADMIN}>
              <div className="flex min-w-0 items-center gap-2.5">
                <Skeleton className="size-7 shrink-0 rounded-full" />
                <Skeleton className={`h-3.5 ${row.name}`} />
              </div>

              <div className="flex items-center gap-2 [@media(max-width:1024px)]:col-start-2 [@media(max-width:1024px)]:row-start-1 [@media(max-width:1024px)]:justify-self-end">
                <Skeleton className="size-2 shrink-0 rounded-full" />
                <Skeleton className={`h-3 ${row.status}`} />
              </div>

              <div className="[@media(max-width:1024px)]:col-start-1 [@media(max-width:1024px)]:row-start-2 [@media(max-width:1024px)]:pl-9">
                <Skeleton className="h-7 w-28 rounded-control" />
              </div>

              <div className="flex items-center justify-end gap-1.5 [@media(max-width:1024px)]:col-start-2 [@media(max-width:1024px)]:row-start-2 [@media(max-width:1024px)]:justify-self-end">
                <Skeleton className="h-7 w-16 rounded-control" />
                <Skeleton className="h-7 w-16 rounded-control" />
              </div>
            </div>
          </li>
        ))}
      </ul>
    </Card>
  );
}
