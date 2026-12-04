export function DeployWizardSkeleton() {
  return (
    <div className="flex flex-col gap-6" aria-busy="true" aria-label="Loading the deploy form">
      <div className="flex items-center gap-3 border-b border-border pb-3">
        {[0, 1, 2].map((index) => (
          <div key={index} className="h-5 w-16 animate-pulse rounded bg-surface-2" />
        ))}
      </div>
      <div className="overflow-hidden rounded-lg border border-border bg-bg">
        <div className="border-b border-border bg-surface-2/40 px-4 py-3">
          <div className="h-3.5 w-32 animate-pulse rounded bg-surface-2" />
        </div>
        <div className="p-4">
          <div className="h-3 w-28 animate-pulse rounded bg-surface-2" />
          <div className="mt-2 h-8 w-full max-w-md animate-pulse rounded-control bg-surface-2" />
        </div>
        <div className="flex justify-end border-t border-border bg-surface-2/30 px-4 py-2.5">
          <div className="h-8 w-24 animate-pulse rounded-control bg-surface-2" />
        </div>
      </div>
    </div>
  );
}
