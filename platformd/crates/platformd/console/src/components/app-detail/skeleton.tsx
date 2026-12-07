import { Fragment } from "react";

import { PageActions, PageHead, PageSub } from "@/components/page";
import { Card, CardHeader, CardTitle } from "@/components/ui/card";
import { Skeleton } from "@/components/ui/skeleton";

const WIDTHS = ["w-[7rem]", "w-[4rem]", "w-[10rem]", "w-[3rem]", "w-[5.5rem]"];
const FACTS = ["Deployment", "Route", "Image", "Backup"];

export function AppDetailSkeleton({ name }: { name: string }) {
  return (
    <>
      <PageHead>
        <div>
          <h1>{name}</h1>
          <PageSub>
            <span aria-hidden="true" className="skeleton mt-[0.2rem] block h-[0.7rem] w-40 rounded-control" />
          </PageSub>
        </div>
        <PageActions>
          <Skeleton className="h-7 w-16" />
          <Skeleton className="h-7 w-16" />
          <Skeleton className="h-7 w-16" />
        </PageActions>
      </PageHead>
      <div role="status" aria-busy="true" aria-label={`Loading ${name}`}>
        <span className="sr-only">{`Loading ${name}`}</span>
        <Card>
          <div className="flex flex-wrap items-center gap-x-3 gap-y-2 border-l-2 border-border-strong px-4 py-[0.9rem]">
            <Skeleton className="h-[0.7rem] w-16" />
            <Skeleton className="h-[0.7rem] w-64 max-w-full" />
            <span className="mt-px block basis-full pl-4">
              <Skeleton className="h-[0.7rem] w-1/2" />
            </span>
            <div className="flex items-center justify-end gap-1.5">
              <Skeleton className="h-7 w-16" />
            </div>
          </div>
          <dl className="m-0 grid grid-cols-[max-content_minmax(0,1fr)] gap-x-5 gap-y-[0.4rem] px-4 pb-4 pt-1 [@media(max-width:720px)]:grid-cols-1 [@media(max-width:720px)]:gap-y-[0.15rem]">
            {FACTS.map((fact, index) => (
              <Fragment key={fact}>
                <dt className="self-center text-[11px] uppercase tracking-[0.06em] text-muted [@media(max-width:720px)]:pt-[0.4rem]">
                  {fact}
                </dt>
                <dd className="m-0 min-w-0">
                  <Skeleton className={`h-[0.7rem] ${WIDTHS[index % WIDTHS.length]}`} />
                </dd>
              </Fragment>
            ))}
          </dl>
        </Card>
        <Card className="mt-3">
          <CardHeader>
            <CardTitle>Routes</CardTitle>
          </CardHeader>
          <div className="flex flex-col gap-3 px-4 pb-4">
            <Skeleton className="h-[0.7rem] w-full max-w-md" />
            <Skeleton className="h-8 w-full" />
          </div>
        </Card>
        <Card className="mt-4">
          <CardHeader>
            <CardTitle>Recent logs</CardTitle>
          </CardHeader>
          <div className="flex flex-col gap-[0.3rem] px-4 pb-4">
            {Array.from({ length: 6 }, (_, index) => (
              <Skeleton key={index} className={`h-[0.7rem] ${index % 3 === 2 ? "w-2/3" : "w-full"}`} />
            ))}
          </div>
        </Card>
      </div>
    </>
  );
}
