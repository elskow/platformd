import { ConnectRepoHeader } from "@/components/projects/new-wizard-chrome";
import { Skeleton } from "@/components/ui/skeleton";

export function ProjectNewSkeleton() {
  return (
    <div className="flex flex-col gap-6 pb-12" role="status" aria-busy="true" aria-label="Loading GitHub setup">
      <span className="sr-only">Loading GitHub setup</span>
      <ConnectRepoHeader />
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-border pb-4">
        <div className="flex flex-wrap items-center gap-3">
          <Skeleton className="h-5 w-24" />
          <Skeleton className="h-5 w-20" />
          <Skeleton className="h-5 w-20" />
        </div>
        <Skeleton className="h-4 w-20" />
      </div>
      <div className="overflow-hidden rounded-card border border-border bg-surface">
        <div className="border-b border-border bg-surface-2/40 px-4 py-3">
          <Skeleton className="h-4 w-40" />
        </div>
        <div className="grid gap-4 p-4 sm:grid-cols-2">
          <Skeleton className="h-9 w-full" />
          <Skeleton className="h-9 w-full" />
          <Skeleton className="h-9 w-full sm:col-span-2" />
        </div>
        <div className="flex flex-wrap items-center justify-between gap-3 border-t border-border bg-surface-2/30 px-4 py-3">
          <Skeleton className="h-8 w-24" />
          <Skeleton className="h-8 w-28" />
        </div>
      </div>
    </div>
  );
}
