import { Skeleton } from "@/components/ui/skeleton";

export function DeployWizardSkeleton() {
  return (
    <div className="flex flex-col gap-6" role="status" aria-busy="true" aria-label="Loading the deploy form">
      <span className="sr-only">Loading the deploy form</span>
      <div className="flex items-center gap-3 border-b border-border pb-3">
        {[0, 1, 2].map((index) => (
          <Skeleton key={index} className="h-5 w-16" />
        ))}
      </div>
      <div className="overflow-hidden rounded-card border border-border bg-surface">
        <div className="border-b border-border bg-surface-2/50 px-4 py-3">
          <Skeleton className="h-3.5 w-32" />
        </div>
        <div className="p-4">
          <Skeleton className="h-3 w-28" />
          <Skeleton className="mt-2 h-8 w-full max-w-md" />
        </div>
        <div className="flex justify-end border-t border-border bg-surface-2/30 px-4 py-2.5">
          <Skeleton className="h-8 w-24" />
        </div>
      </div>
    </div>
  );
}
