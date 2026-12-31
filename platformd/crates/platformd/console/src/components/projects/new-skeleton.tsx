import { ConnectRepoHeader } from "@/components/projects/new-wizard-chrome";
import { Skeleton } from "@/components/ui/skeleton";

export function ProjectNewSkeleton() {
  return (
    <div className="flex flex-col gap-5 pb-12" role="status" aria-busy="true" aria-label="Loading GitHub setup">
      <span className="sr-only">Loading GitHub setup</span>
      <ConnectRepoHeader />
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-border pb-3">
        <div className="flex flex-wrap items-center gap-4">
          {[0, 1, 2].map((index) => (
            <div key={index} className="flex items-center gap-2">
              <Skeleton className="size-5 rounded-full" />
              <Skeleton className="h-3.5 w-20" />
            </div>
          ))}
        </div>
        <Skeleton className="h-3.5 w-20" />
      </div>
      <div className="overflow-hidden rounded-card border border-border bg-surface">
        <div className="border-b border-border bg-surface-2/50 px-4 py-3">
          <Skeleton className="h-3.5 w-40" />
        </div>
        <div className="grid gap-4 p-4 sm:grid-cols-2">
          <div className="flex flex-col gap-1.5">
            <Skeleton className="h-3 w-20" />
            <Skeleton className="h-8 w-full rounded-control" />
          </div>
          <div className="flex flex-col gap-1.5">
            <Skeleton className="h-3 w-20" />
            <Skeleton className="h-8 w-full rounded-control" />
          </div>
          <div className="flex flex-col gap-1.5 sm:col-span-2">
            <Skeleton className="h-3 w-24" />
            <Skeleton className="h-8 w-full rounded-control" />
          </div>
        </div>
        <div className="flex flex-wrap items-center justify-between gap-3 border-t border-border bg-surface-2/30 px-4 py-2.5">
          <Skeleton className="h-8 w-24 rounded-control" />
          <Skeleton className="h-8 w-28 rounded-control" />
        </div>
      </div>
    </div>
  );
}
