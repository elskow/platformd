import { SkeletonListCard } from "@/components/skeletons";
import { Skeleton } from "@/components/ui/skeleton";

export function RegistriesSkeleton() {
  return (
    <div className="flex flex-col gap-6" role="status" aria-busy="true" aria-label="Loading registries">
      <span className="sr-only">Loading registries</span>
      <SkeletonListCard
        rows={3}
        row={() => (
          <>
            <div className="flex min-w-0 items-center gap-2.5">
              <Skeleton className="size-4 rounded-control" />
              <Skeleton className="h-4 w-36" />
            </div>
            <Skeleton className="h-7 w-20" />
          </>
        )}
      />
    </div>
  );
}
