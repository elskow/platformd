export function RegistriesSkeleton() {
  return (
    <div className="flex flex-col gap-6" aria-busy="true" aria-label="Loading registries">
      <div className="h-8 w-full max-w-md animate-pulse rounded-control bg-surface-2" />
      <div className="overflow-hidden rounded-lg border border-border bg-bg">
        <div className="border-b border-border bg-surface-2/40 px-4 py-3">
          <div className="h-3.5 w-32 animate-pulse rounded bg-surface-2" />
        </div>
        <div className="divide-y divide-border">
          {[0, 1, 2].map((index) => (
            <div key={index} className="flex items-center justify-between gap-4 px-4 py-3.5">
              <div className="flex items-center gap-3">
                <div className="size-7 animate-pulse rounded-control bg-surface-2" />
                <div className="h-4 w-36 animate-pulse rounded bg-surface-2" />
              </div>
              <div className="h-7 w-20 animate-pulse rounded bg-surface-2" />
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
