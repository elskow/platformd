import { SkeletonListCard } from "@/components/skeletons";
import { Skeleton } from "@/components/ui/skeleton";

export function RecentActivitySkeleton() {
  return (
    <section role="status" aria-busy="true" aria-label="Loading recent activity">
      <span className="sr-only">Loading recent activity</span>
      <div className="mb-2.5 flex items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <Skeleton className="h-4 w-28" />
          <Skeleton className="size-4.5 rounded-full" />
        </div>
        <Skeleton className="h-7 w-20" />
      </div>
      <SkeletonListCard
        header={false}
        rows={5}
        row={() => (
          <>
            <div className="flex min-w-0 flex-wrap items-center gap-2">
              <Skeleton className="size-5 rounded-full" />
              <Skeleton className="h-3.5 w-20" />
              <Skeleton className="h-3.5 w-28" />
              <Skeleton className="h-4 w-24" />
            </div>
            <Skeleton className="h-3 w-12" />
          </>
        )}
      />
    </section>
  );
}
