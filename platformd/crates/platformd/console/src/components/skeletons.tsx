import { Link } from "@tanstack/react-router";
import type { ReactNode } from "react";
import { Field, FormGrid } from "@/components/field";
import { PageActions, PageHead, PageSub } from "@/components/page";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card";
import { Skeleton } from "@/components/ui/skeleton";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
  tableWrapClass,
} from "@/components/ui/table";

const WIDTHS = ["w-[7rem]", "w-[4rem]", "w-[10rem]", "w-[3rem]", "w-[5.5rem]"];

function Status({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div role="status" aria-busy="true" aria-label={label}>
      <span className="sr-only">{label}</span>
      {children}
    </div>
  );
}

export function SkeletonTable({ headers, rows }: { headers: string[]; rows: number }) {
  return (
    <div className={tableWrapClass}>
      <Table>
        <TableHeader>
          <TableRow>
            {headers.map((header) => (
              <TableHead key={header}>{header}</TableHead>
            ))}
          </TableRow>
        </TableHeader>
        <TableBody>
          {Array.from({ length: rows }, (_, row) => (
            <TableRow key={row}>
              {headers.map((header, col) => (
                <TableCell key={header} data-label={header}>
                  <Skeleton className={`h-3 ${WIDTHS[(row * headers.length + col) % WIDTHS.length]}`} />
                </TableCell>
              ))}
            </TableRow>
          ))}
        </TableBody>
      </Table>
    </div>
  );
}

export function TableCardSkeleton({ headers, rows }: { headers: string[]; rows: number }) {
  return (
    <Card>
      <SkeletonTable headers={headers} rows={rows} />
    </Card>
  );
}

export function TablePageSkeleton({
  title,
  sub,
  headers,
  rows,
  filters = false,
  label,
  children,
}: {
  title: string;
  sub: string;
  headers: string[];
  rows: number;
  filters?: boolean;
  label: string;
  children?: ReactNode;
}) {
  return (
    <>
      <PageHead className="mb-6">
        <div>
          <h1>{title}</h1>
          <PageSub>{sub}</PageSub>
        </div>
      </PageHead>
      <Status label={label}>
        {filters ? (
          <div className="mb-4 flex flex-wrap items-end gap-4">
            <div className="flex min-w-64 max-w-[20rem] flex-1 flex-col gap-1.5">
              <Skeleton className="h-3 w-12" />
              <Skeleton className="h-8 w-full" />
            </div>
            <div className="flex items-center gap-2">
              <Skeleton className="size-4" />
              <Skeleton className="h-3 w-20" />
            </div>
          </div>
        ) : null}
        <TableCardSkeleton headers={headers} rows={rows} />
        {children}
      </Status>
    </>
  );
}

export function FormCardSkeleton({
  title,
  description,
  fields,
}: {
  title?: string;
  description?: string;
  fields: number;
}) {
  return (
    <Card>
      {title ? (
        <CardHeader>
          <CardTitle>{title}</CardTitle>
          {description ? <CardDescription>{description}</CardDescription> : null}
        </CardHeader>
      ) : null}
      <FormGrid>
        {Array.from({ length: fields }, (_, index) => (
          <Field key={index}>
            <Skeleton className="h-3 w-16" />
            <Skeleton className="h-8 w-full" />
          </Field>
        ))}
      </FormGrid>
      <CardFooter>
        <Skeleton className="h-8 w-28" />
        <Skeleton className="h-3 w-64 max-w-full" />
      </CardFooter>
    </Card>
  );
}

export function FormPageSkeleton({
  title,
  sub,
  fields,
  label,
  cancelTo,
}: {
  title: string;
  sub: string;
  fields: number;
  label: string;
  cancelTo: string;
}) {
  return (
    <>
      <PageHead className="mb-6">
        <div>
          <h1>{title}</h1>
          <PageSub>{sub}</PageSub>
        </div>
        <PageActions>
          <Button size="sm" asChild>
            <Link to={cancelTo}>Cancel</Link>
          </Button>
        </PageActions>
      </PageHead>
      <Status label={label}>
        <FormCardSkeleton fields={fields} />
      </Status>
    </>
  );
}

export function EditorCardSkeleton() {
  return (
    <Card>
      <CardContent>
        <div className="flex min-w-0 flex-1 flex-col gap-1.5">
          <div className="flex items-center justify-between gap-3">
            <Skeleton className="h-5 w-32" />
            <div className="flex items-center gap-2">
              <Skeleton className="h-7 w-20" />
              <Skeleton className="h-7 w-20" />
            </div>
          </div>
          <Skeleton className="mt-2 h-[19rem] w-full" />
        </div>
      </CardContent>
    </Card>
  );
}

export function SkeletonStats({ cells = 3, className = "" }: { cells?: number; className?: string }) {
  return (
    <div
      className={`grid grid-cols-3 gap-px overflow-hidden rounded-card border border-border bg-border [@media(max-width:820px)]:grid-cols-1 ${className}`}
    >
      {Array.from({ length: cells }, (_, index) => (
        <div key={index} className="bg-surface p-4 sm:p-5">
          <Skeleton className="h-3 w-24" />
          <Skeleton className="mt-2.5 h-6 w-16" />
          <Skeleton className="mt-2 h-3 w-32" />
        </div>
      ))}
    </div>
  );
}

export function SkeletonToolbar({ compact = false, className = "" }: { compact?: boolean; className?: string }) {
  return (
    <div className={`flex flex-wrap items-center justify-between gap-3 ${className}`}>
      <Skeleton className={compact ? "h-8 w-full max-w-md" : "h-8 min-w-52 flex-1"} />
      {compact ? null : <Skeleton className="h-8 w-52" />}
    </div>
  );
}

export function SkeletonListCard({
  rows = 4,
  header = true,
  className = "",
  row,
}: {
  rows?: number;
  header?: boolean;
  className?: string;
  row?: (index: number) => ReactNode;
}) {
  return (
    <div className={`overflow-hidden rounded-card border border-border bg-surface ${className}`}>
      {header ? (
        <div className="border-b border-border bg-surface-2/50 px-4 py-2.5">
          <Skeleton className="h-3.5 w-28" />
        </div>
      ) : null}
      <div className="divide-y divide-border">
        {Array.from({ length: rows }, (_, index) => (
          <div key={index} className="flex items-center justify-between gap-4 px-4 py-3">
            {row ? (
              row(index)
            ) : (
              <>
                <div className="flex items-center gap-3">
                  <Skeleton className="size-7 rounded-full" />
                  <Skeleton className="h-4 w-28" />
                </div>
                <Skeleton className="h-7 w-20" />
              </>
            )}
          </div>
        ))}
      </div>
    </div>
  );
}

function DeploymentCardSkeleton({ members }: { members: number }) {
  return (
    <Card>
      <section>
        <CardHeader>
          <div className="flex min-w-0 items-center gap-2.5">
            <Skeleton className="h-4 w-24" />
            <Skeleton className="h-3 w-16" />
            <Skeleton className="h-3 w-20" />
          </div>
          <div className="flex gap-1.5">
            <Skeleton className="h-7 w-16" />
            <Skeleton className="h-7 w-16" />
          </div>
        </CardHeader>
        <SkeletonTable headers={["App", "State", "Kind", "Port", "Route", "Actions"]} rows={members} />
      </section>
    </Card>
  );
}

export function AppsSkeleton() {
  return (
    <>
      <PageHead className="mb-6">
        <div>
          <h1>Apps</h1>
          <PageSub>Manage container deployments, connected GitHub Nix repositories, routes, and secrets.</PageSub>
        </div>
        <PageActions>
          <Skeleton className="h-8 w-24" />
          <Skeleton className="h-8 w-28" />
          <Skeleton className="h-8 w-32" />
        </PageActions>
      </PageHead>
      <Status label="Loading apps">
        <div className="mb-6 flex min-w-0 flex-wrap items-center gap-2.5 sm:gap-3">
          <Skeleton className="h-8 min-w-52 flex-1" />
          <Skeleton className="h-8 w-52" />
          <Skeleton className="h-8 w-full sm:w-64" />
        </div>
        <div className="grid gap-3">
          <DeploymentCardSkeleton members={3} />
          <DeploymentCardSkeleton members={2} />
        </div>
      </Status>
    </>
  );
}

const STAT_GRID =
  "mb-6 grid grid-cols-4 gap-px overflow-hidden rounded-card border border-border bg-border [@media(max-width:820px)]:grid-cols-2";
const STAT_CELL = "flex min-w-0 flex-col justify-between bg-surface p-4 sm:p-5";

function StatSkeleton({ meter }: { meter: boolean }) {
  return (
    <div className={STAT_CELL}>
      <div className="flex items-center justify-between gap-2">
        <Skeleton className="h-3 w-20" />
        <Skeleton className="size-4 rounded-code" />
      </div>
      <Skeleton className="mt-2.5 h-6 w-16" />
      <Skeleton className="mt-2 h-3 w-28" />
      {meter ? <Skeleton className="mt-3 h-1.5 w-full rounded-full" /> : null}
    </div>
  );
}

function ChartSkeleton() {
  return (
    <Card>
      <CardContent className="flex flex-col gap-4">
        <div className="flex items-center justify-between gap-3">
          <Skeleton className="h-3.5 w-28" />
          <Skeleton className="h-3 w-20" />
        </div>
        <Skeleton className="h-28 w-full" />
        <div className="flex justify-between border-t border-border pt-2">
          <Skeleton className="h-3 w-10" />
          <Skeleton className="h-3 w-10" />
          <Skeleton className="h-3 w-10" />
        </div>
      </CardContent>
    </Card>
  );
}

export function DashboardSkeleton() {
  return (
    <>
      <PageHead className="mb-6">
        <div>
          <h1>Dashboard</h1>
          <PageSub>Monitor your server and manage your running apps.</PageSub>
        </div>
        <PageActions>
          <Skeleton className="h-8 w-24" />
          <Skeleton className="h-8 w-32" />
        </PageActions>
      </PageHead>
      <Status label="Loading node health">
        <div className={STAT_GRID}>
          <StatSkeleton meter={false} />
          <StatSkeleton meter={true} />
          <StatSkeleton meter={false} />
          <StatSkeleton meter={false} />
        </div>
        <div className="mb-6 grid grid-cols-2 gap-4 [@media(max-width:820px)]:grid-cols-1">
          <ChartSkeleton />
          <ChartSkeleton />
        </div>
        <h2 className="mb-3">Needs attention</h2>
        <TableCardSkeleton headers={["App", "State", "Next step"]} rows={3} />
      </Status>
    </>
  );
}
