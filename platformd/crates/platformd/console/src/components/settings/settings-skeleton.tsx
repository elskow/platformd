import { Skeleton } from "@/components/ui/skeleton";

export function SettingsSkeleton() {
  return (
    <div className="flex flex-col gap-4" role="status" aria-busy="true" aria-label="Loading settings">
      <span className="sr-only">Loading settings</span>
      <div className="overflow-hidden rounded-card border border-border bg-surface">
        <div className="border-b border-border bg-surface-2/50 px-4 py-3">
          <Skeleton className="h-3.5 w-36" />
        </div>
        <div className="grid grid-cols-1 gap-4 p-4 sm:grid-cols-2">
          <div className="flex flex-col gap-1.5">
            <Skeleton className="h-3 w-20" />
            <Skeleton className="h-8 w-full rounded-control" />
            <Skeleton className="h-3 w-44 max-w-full" />
          </div>
          <div className="flex flex-col gap-1.5">
            <Skeleton className="h-3 w-20" />
            <Skeleton className="h-8 w-full rounded-control" />
            <Skeleton className="h-3 w-36 max-w-full" />
          </div>
        </div>
      </div>

      <div className="overflow-hidden rounded-card border border-border bg-surface">
        <div className="border-b border-border bg-surface-2/50 px-4 py-3">
          <Skeleton className="h-3.5 w-32" />
        </div>
        <div className="flex flex-col gap-4 p-4">
          <div className="flex items-start gap-2.5">
            <Skeleton className="mt-0.5 size-4 shrink-0 rounded-code" />
            <div className="flex flex-col gap-1.5">
              <Skeleton className="h-3.5 w-44" />
              <Skeleton className="h-3 w-64 max-w-full" />
            </div>
          </div>
          <div className="flex flex-col gap-1.5">
            <div className="flex items-center justify-between gap-2">
              <Skeleton className="h-3 w-32" />
              <div className="flex items-center gap-1.5">
                <Skeleton className="h-5 w-8 rounded-code" />
                <Skeleton className="h-5 w-16 rounded-code" />
                <Skeleton className="h-5 w-10 rounded-code" />
              </div>
            </div>
            <Skeleton className="h-8 w-full max-w-xs rounded-control" />
          </div>
        </div>
      </div>

      <div className="overflow-hidden rounded-card border border-border bg-surface">
        <div className="border-b border-border bg-surface-2/50 px-4 py-3">
          <Skeleton className="h-3.5 w-40" />
        </div>
        <div className="grid grid-cols-1 gap-4 p-4 sm:grid-cols-3">
          {[0, 1, 2].map((index) => (
            <div key={index} className="flex flex-col gap-1.5">
              <Skeleton className="h-3 w-24" />
              <Skeleton className="h-8 w-full rounded-control" />
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
