import { PageActions, PageBreadcrumb, PageHead, PageSub } from "@/components/page";
import { Card, CardContent } from "@/components/ui/card";
import { Skeleton } from "@/components/ui/skeleton";

const FACTS = [
  { label: "Deployment", width: "w-24" },
  { label: "Route", width: "w-40" },
  { label: "Image", width: "w-36" },
  { label: "Backup", width: "w-28" },
] as const;

const LOG_LINES = [
  "w-4/5",
  "w-3/5",
  "w-11/12",
  "w-2/3",
  "w-5/6",
  "w-1/2",
  "w-3/4",
  "w-4/5",
  "w-2/5",
  "w-3/5",
] as const;

export function AppDetailSkeleton({ name }: { name: string }) {
  return (
    <div
      className="flex min-h-0 flex-1 flex-col [@media(min-width:821px)]:h-[calc(100dvh-8.5rem)] [@media(min-width:821px)]:overflow-hidden"
      role="status"
      aria-busy="true"
      aria-label={`Loading ${name}`}
    >
      <span className="sr-only">{`Loading ${name}`}</span>

      <PageHead className="mb-5 shrink-0">
        <div>
          <PageBreadcrumb
            items={[
              { label: "Apps", to: "/apps" },
              { label: name, mono: true },
            ]}
          />
          <h1>{name}</h1>
          <PageSub>
            <Skeleton className="mt-0.5 inline-block h-3.5 w-48 align-middle" />
          </PageSub>
        </div>

        <PageActions>
          <Skeleton className="h-7 w-16 rounded-control" />
          <Skeleton className="h-7 w-20 rounded-control" />
          <Skeleton className="h-7 w-18 rounded-control" />
        </PageActions>
      </PageHead>

      <Card className="shrink-0 overflow-hidden">
        <CardContent className="p-0">
          <div className="flex flex-wrap items-center justify-between gap-3 border-b border-border bg-surface-2/40 px-4 py-3">
            <div className="flex min-w-0 flex-col gap-1.5">
              <div className="flex items-center gap-2.5">
                <Skeleton className="size-2 shrink-0 rounded-full" />
                <Skeleton className="h-3.5 w-16" />
                <Skeleton className="h-3.5 w-44 max-w-full" />
              </div>
              <Skeleton className="h-3 w-64 max-w-full" />
            </div>

            <div className="flex items-center gap-2">
              <Skeleton className="h-7 w-20 rounded-control" />
              <Skeleton className="h-7 w-16 rounded-control" />
            </div>
          </div>

          <dl className="m-0 grid grid-cols-1 divide-y divide-border sm:grid-cols-2 sm:divide-y-0 lg:grid-cols-4 lg:divide-x">
            {FACTS.map((fact, index) => (
              <div
                key={fact.label}
                className={`px-4 py-3.5 ${
                  index === 1
                    ? "sm:border-l sm:border-border lg:border-l-0"
                    : index === 2
                      ? "sm:border-t sm:border-border lg:border-t-0"
                      : index === 3
                        ? "sm:border-l sm:border-t sm:border-border lg:border-l-0 lg:border-t-0"
                        : ""
                }`}
              >
                <dt className="text-[11px] font-medium uppercase tracking-[0.06em] text-muted">{fact.label}</dt>
                <dd className="m-0 mt-2">
                  <Skeleton className={`h-3.5 max-w-full ${fact.width}`} />
                </dd>
              </div>
            ))}
          </dl>
        </CardContent>
      </Card>

      <Card className="mt-4 flex min-h-[16rem] flex-1 flex-col overflow-hidden">
        <div className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2/50 px-4 py-2.5">
          <div className="flex items-center gap-2">
            <h2 className="m-0 text-[13px] font-semibold tracking-[-0.01em] text-fg">Logs</h2>
            <Skeleton className="h-5 w-12 rounded-full" />
          </div>
          <div className="flex flex-wrap items-center gap-1.5">
            <Skeleton className="h-7 w-40 rounded-control [@media(max-width:820px)]:hidden" />
            <Skeleton className="h-7 w-24 rounded-control" />
            <Skeleton className="h-7 w-16 rounded-control" />
            <Skeleton className="h-7 w-7 rounded-control" />
          </div>
        </div>

        <div className="flex flex-1 flex-col gap-2.5 overflow-hidden bg-bg/60 p-4">
          {LOG_LINES.map((width, index) => (
            <div key={index} className="flex items-center gap-3">
              <Skeleton className="h-3 w-16 shrink-0" />
              <Skeleton className={`h-3 ${width}`} />
            </div>
          ))}
        </div>
      </Card>
    </div>
  );
}
