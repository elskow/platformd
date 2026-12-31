import { Link } from "@tanstack/react-router";
import type { ReactNode } from "react";
import { Field, FormGrid } from "@/components/field";
import { PageActions, PageHead, PageStack, PageSub } from "@/components/page";
import { Button } from "@/components/ui/button";
import { Card, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card";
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

function Status({ label, className, children }: { label: string; className?: string; children: ReactNode }) {
  return (
    <div role="status" aria-busy="true" aria-label={label} className={className}>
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
    <PageStack>
      <PageHead>
        <div>
          <h1>{title}</h1>
          <PageSub>{sub}</PageSub>
        </div>
      </PageHead>
      <Status label={label} className="flex flex-col gap-5 sm:gap-6">
        {filters ? (
          <div className="flex flex-wrap items-end gap-4">
            <div className="flex min-w-64 max-w-[20rem] flex-1 flex-col gap-1.5">
              <Skeleton className="h-3 w-12" />
              <Skeleton className="h-8 w-full rounded-control" />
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
    </PageStack>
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
            <Skeleton className="h-8 w-full rounded-control" />
          </Field>
        ))}
      </FormGrid>
      <CardFooter>
        <Skeleton className="h-8 w-28 rounded-control" />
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
    <PageStack>
      <PageHead>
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
    </PageStack>
  );
}

const CODE_LINES = [
  { indent: "pl-0", width: "w-20" },
  { indent: "pl-4", width: "w-32" },
  { indent: "pl-8", width: "w-56" },
  { indent: "pl-8", width: "w-24" },
  { indent: "pl-8", width: "w-28" },
  { indent: "pl-8", width: "w-44" },
  { indent: "pl-4", width: "w-28" },
  { indent: "pl-8", width: "w-64" },
  { indent: "pl-8", width: "w-36" },
  { indent: "pl-12", width: "w-40" },
  { indent: "pl-0", width: "w-16" },
  { indent: "pl-4", width: "w-48" },
  { indent: "pl-8", width: "w-32" },
  { indent: "pl-8", width: "w-52" },
] as const;

export function EditorCardSkeleton() {
  return (
    <Card className="flex min-h-0 flex-1 flex-col overflow-hidden" role="status" aria-busy="true" aria-label="Loading editor">
      <span className="sr-only">Loading editor</span>
      <div className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2/50 px-4 py-2.5">
        <div className="flex min-w-0 items-center gap-2">
          <Skeleton className="size-4 shrink-0" />
          <Skeleton className="h-3.5 w-44 max-w-full" />
        </div>
        <div className="flex items-center gap-1.5">
          <Skeleton className="h-7 w-16 rounded-control" />
          <Skeleton className="h-7 w-16 rounded-control" />
          <Skeleton className="h-7 w-7 rounded-control" />
        </div>
      </div>

      <div className="flex min-h-[19rem] flex-1 overflow-hidden bg-bg/50">
        <div
          aria-hidden="true"
          className="flex w-10 shrink-0 select-none flex-col items-end gap-[11px] border-r border-border/60 px-2.5 py-3.5 font-mono text-[11px] leading-[14px] tabular-nums text-faint/50"
        >
          {CODE_LINES.map((_, index) => (
            <span key={index}>{index + 1}</span>
          ))}
        </div>
        <div className="flex min-w-0 flex-1 flex-col gap-[11px] px-4 py-3.5">
          {CODE_LINES.map((line, index) => (
            <div key={index} className={line.indent}>
              <Skeleton className={`h-[14px] max-w-full ${line.width}`} />
            </div>
          ))}
        </div>
      </div>

      <div className="flex shrink-0 items-center justify-between gap-3 border-t border-border bg-surface-2/30 px-4 py-2">
        <div className="flex items-center gap-3">
          <Skeleton className="h-3 w-16" />
          <Skeleton className="h-3 w-20" />
        </div>
        <Skeleton className="h-3 w-20" />
      </div>
    </Card>
  );
}

export function EditAppSkeleton() {
  return (
    <div className="flex min-w-0 flex-col gap-4" role="status" aria-busy="true" aria-label="Loading app configuration">
      <span className="sr-only">Loading app configuration</span>

      <div className="flex items-center gap-5 border-b border-border pb-2.5">
        <Skeleton className="h-4 w-16" />
        <Skeleton className="h-4 w-28" />
        <Skeleton className="h-4 w-28" />
      </div>

      <Card className="flex flex-wrap items-center justify-between gap-3 px-4 py-3">
        <div className="flex min-w-0 flex-1 flex-wrap items-center gap-3">
          <Skeleton className="h-3.5 w-14" />
          <Skeleton className="h-8 w-full max-w-sm rounded-control" />
        </div>
        <div className="flex items-center gap-2">
          <Skeleton className="h-7 w-18 rounded-control" />
          <Skeleton className="h-7 w-16 rounded-control" />
        </div>
      </Card>

      <Card className="overflow-hidden">
        <div className="flex items-center justify-between gap-2 border-b border-border bg-surface-2/50 px-4 py-3">
          <Skeleton className="h-3.5 w-24" />
          <Skeleton className="h-3 w-36" />
        </div>
        <div className="flex flex-col gap-4 p-4">
          <div className="flex flex-col gap-1.5">
            <Skeleton className="h-3 w-14" />
            <div className="flex gap-2">
              <Skeleton className="h-8 min-w-0 flex-1 rounded-control" />
              <Skeleton className="h-8 w-24 shrink-0 rounded-control" />
            </div>
          </div>

          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
            <div className="flex flex-col gap-1.5">
              <Skeleton className="h-3 w-12" />
              <Skeleton className="h-8 w-full rounded-control" />
            </div>
            <div className="flex flex-col gap-1.5">
              <Skeleton className="h-3 w-12" />
              <Skeleton className="h-8 w-full rounded-control" />
            </div>
          </div>

          <div className="flex flex-col gap-1.5">
            <div className="flex items-center justify-between gap-2">
              <Skeleton className="h-3 w-20" />
              <div className="flex items-center gap-1.5">
                <Skeleton className="h-5 w-12 rounded-code" />
                <Skeleton className="h-5 w-12 rounded-code" />
                <Skeleton className="h-5 w-12 rounded-code" />
              </div>
            </div>
            <Skeleton className="h-8 w-full max-w-xs rounded-control" />
          </div>

          <div className="flex flex-col gap-1.5">
            <Skeleton className="h-3 w-20" />
            <Skeleton className="h-8 w-full rounded-control" />
          </div>
        </div>
      </Card>
    </div>
  );
}
