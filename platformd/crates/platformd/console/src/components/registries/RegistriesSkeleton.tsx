import { ROW_GRID_ADMIN } from "@/components/registries/row-grid";
import { Card } from "@/components/ui/card";
import { Skeleton } from "@/components/ui/skeleton";

const HOST_WIDTHS = ["w-36", "w-44", "w-28"] as const;

export function RegistriesSkeleton() {
  return (
    <Card
      className="flex min-h-0 flex-col overflow-hidden"
      role="status"
      aria-busy="true"
      aria-label="Loading registries"
    >
      <span className="sr-only">Loading registries</span>
      <div className="flex shrink-0 items-center justify-between gap-2 border-b border-border bg-surface-2/50 px-4 py-2.5">
        <div className="flex items-center gap-2">
          <h2 className="m-0 text-[13px] font-semibold tracking-[-0.01em] text-fg">Configured hosts</h2>
          <Skeleton className="h-5 w-6 rounded-full" />
        </div>
      </div>

      <div
        aria-hidden="true"
        className={`${ROW_GRID_ADMIN} shrink-0 border-b border-border bg-surface-2/30 px-4 py-2 text-[11px] font-medium uppercase tracking-[0.05em] text-faint [@media(max-width:820px)]:hidden`}
      >
        <span>Host</span>
        <span>Credentials</span>
        <span className="text-right">Actions</span>
      </div>

      <ul className="m-0 list-none divide-y divide-border p-0">
        {HOST_WIDTHS.map((width, index) => (
          <li key={index} className="px-4 py-3">
            <div className={ROW_GRID_ADMIN}>
              <div className="flex min-w-0 items-center gap-2.5">
                <Skeleton className="size-4 shrink-0" />
                <Skeleton className={`h-3.5 ${width} max-w-full`} />
              </div>

              <div className="[@media(max-width:820px)]:col-start-1 [@media(max-width:820px)]:row-start-2 [@media(max-width:820px)]:pl-6">
                <Skeleton className="h-3 w-24" />
              </div>

              <div className="flex justify-end [@media(max-width:820px)]:col-start-2 [@media(max-width:820px)]:row-start-1">
                <Skeleton className="h-7 w-18 rounded-control" />
              </div>
            </div>
          </li>
        ))}
      </ul>
    </Card>
  );
}
