import { PageHead, PageStack, PageSub } from "@/components/page";
import { Skeleton } from "@/components/ui/skeleton";

export function GithubSettingsSkeleton() {
  return (
    <PageStack>
      <PageHead>
        <div>
          <h1>GitHub</h1>
          <PageSub>Manage your GitHub App connection and webhook settings.</PageSub>
        </div>
      </PageHead>
      <div className="flex flex-col gap-5" role="status" aria-busy="true" aria-label="Loading GitHub settings">
        <span className="sr-only">Loading GitHub settings</span>
        <div className="flex items-center gap-5 border-b border-border pb-2.5">
          <Skeleton className="h-4 w-20" />
          <Skeleton className="h-4 w-20" />
        </div>
        <div className="overflow-hidden rounded-card border border-border bg-surface">
          <div className="flex items-center justify-between gap-2 border-b border-border bg-surface-2/50 px-4 py-3">
            <div className="flex items-center gap-2">
              <Skeleton className="size-4" />
              <Skeleton className="h-3.5 w-32" />
            </div>
            <Skeleton className="h-5 w-20 rounded-full" />
          </div>
          <div className="grid grid-cols-1 gap-4 border-b border-border p-4 sm:grid-cols-2">
            <div className="flex flex-col gap-1.5">
              <Skeleton className="h-3 w-24" />
              <Skeleton className="h-8 w-full rounded-control" />
            </div>
            <div className="flex flex-col gap-1.5">
              <Skeleton className="h-3 w-28" />
              <Skeleton className="h-8 w-full rounded-control" />
            </div>
          </div>
          <div className="divide-y divide-border">
            {[0, 1].map((index) => (
              <div key={index} className="flex items-center justify-between gap-3 px-4 py-3">
                <div className="flex items-center gap-2.5">
                  <Skeleton className="size-6 rounded-full" />
                  <Skeleton className="h-3.5 w-32" />
                </div>
                <Skeleton className="h-7 w-20 rounded-control" />
              </div>
            ))}
          </div>
        </div>
      </div>
    </PageStack>
  );
}
