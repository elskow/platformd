export function UsersSkeleton() {
  return (
    <div className="flex flex-col gap-6" aria-busy="true" aria-label="Loading users">
      <div className="grid grid-cols-3 gap-px overflow-hidden rounded-lg border border-border bg-border [@media(max-width:820px)]:grid-cols-1">
        {[0, 1, 2].map((index) => (
          <div key={index} className="bg-bg p-4">
            <div className="h-3 w-24 animate-pulse rounded bg-surface-2" />
            <div className="mt-3 h-6 w-14 animate-pulse rounded bg-surface-2" />
            <div className="mt-2 h-3 w-32 animate-pulse rounded bg-surface-2" />
          </div>
        ))}
      </div>

      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="h-8 min-w-55 flex-1 animate-pulse rounded-control bg-surface-2" />
        <div className="h-8 w-52 animate-pulse rounded-control bg-surface-2" />
      </div>

      <div className="overflow-hidden rounded-lg border border-border bg-bg">
        <div className="border-b border-border bg-surface-2/40 px-4 py-3">
          <div className="h-3.5 w-24 animate-pulse rounded bg-surface-2" />
        </div>
        <div className="divide-y divide-border">
          {[0, 1, 2].map((index) => (
            <div key={index} className="flex items-center justify-between gap-4 px-4 py-3.5">
              <div className="flex items-center gap-3">
                <div className="size-7 animate-pulse rounded-full bg-surface-2" />
                <div className="h-4 w-28 animate-pulse rounded bg-surface-2" />
              </div>
              <div className="flex items-center gap-2">
                <div className="h-7 w-24 animate-pulse rounded bg-surface-2" />
                <div className="h-7 w-20 animate-pulse rounded bg-surface-2" />
              </div>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
