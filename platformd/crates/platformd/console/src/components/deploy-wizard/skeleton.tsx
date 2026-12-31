import { Skeleton } from "@/components/ui/skeleton";

export function DeployWizardSkeleton() {
  return (
    <div className="flex flex-col gap-5" role="status" aria-busy="true" aria-label="Loading the deploy form">
      <span className="sr-only">Loading the deploy form</span>
      <div className="flex items-center gap-4 border-b border-border pb-3">
        {[0, 1, 2].map((index) => (
          <div key={index} className="flex items-center gap-2">
            <Skeleton className="size-5 rounded-full" />
            <Skeleton className="h-3.5 w-16" />
          </div>
        ))}
      </div>
      <div className="overflow-hidden rounded-card border border-border bg-surface">
        <div className="flex items-center justify-between gap-2 border-b border-border bg-surface-2/50 px-4 py-3">
          <Skeleton className="h-3.5 w-36" />
          <Skeleton className="h-3 w-24" />
        </div>
        <div className="flex flex-col gap-4 p-4">
          <div className="flex flex-col gap-1.5">
            <Skeleton className="h-3 w-28" />
            <Skeleton className="h-8 w-full max-w-md rounded-control" />
            <Skeleton className="h-3 w-64 max-w-full" />
          </div>
        </div>
        <div className="flex justify-end border-t border-border bg-surface-2/30 px-4 py-2.5">
          <Skeleton className="h-8 w-24 rounded-control" />
        </div>
      </div>
    </div>
  );
}
