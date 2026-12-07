import { SkeletonListCard, SkeletonStats, SkeletonToolbar } from "@/components/skeletons";
import { Skeleton } from "@/components/ui/skeleton";

export function UsersSkeleton() {
  return (
    <div className="flex flex-col gap-6" role="status" aria-busy="true" aria-label="Loading users">
      <span className="sr-only">Loading users</span>
      <SkeletonStats />
      <SkeletonToolbar />
      <SkeletonListCard
        rows={3}
        row={() => (
          <>
            <div className="flex min-w-0 items-center gap-3">
              <Skeleton className="size-7 rounded-full" />
              <Skeleton className="h-4 w-28" />
            </div>
            <div className="flex items-center gap-2">
              <Skeleton className="h-7 w-24" />
              <Skeleton className="h-7 w-20" />
            </div>
          </>
        )}
      />
    </div>
  );
}
