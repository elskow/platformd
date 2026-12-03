import { Link } from "@tanstack/react-router";
import { useId } from "react";
import { Activity, ArrowRight, Boxes, Cpu, Globe, LoaderCircle, Plus, RotateCw, Terminal } from "lucide-react";

import { useSession, useDashboard, useRetry } from "../api/hooks";
import { ApiError } from "../api/client";
import type { Chart, Summary, WorkloadRow } from "../api/client";
import { RecentActivity } from "@/components/recent-activity";
import { StatusDot } from "@/components/status-dot";
import { EmptyState, PageActions, PageHead, PageSub, RetryEmpty } from "@/components/page";
import { DashboardSkeleton } from "@/components/skeletons";
import { Button } from "@/components/ui/button";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow, tableWrapClass } from "@/components/ui/table";

function SectionHeader({ title, count }: { title: string; count?: number }) {
  return (
    <div className="mb-2.5 flex items-center gap-2">
      <h2 className="m-0 text-[13px] font-medium tracking-[-0.01em] text-fg">{title}</h2>
      {typeof count === "number" ? (
        <span className="inline-flex h-4.5 min-w-4.5 items-center justify-center rounded-full border border-border bg-surface-2 px-1.5 font-mono text-[10.5px] tabular-nums text-muted">
          {count}
        </span>
      ) : null}
    </div>
  );
}

function Spark({ chart, label, empty, unit }: { chart: Chart; label: string; empty: string; unit?: "%" | "" }) {
  const gradientId = `spark-${useId().replace(/:/g, "")}`;

  if (!chart.has_data) {
    return (
      <div className="flex h-22 items-center justify-center rounded-control border border-dashed border-border/80 bg-surface-2/30 px-4 text-center">
        <p className="m-0 text-[12px] text-muted">{empty}</p>
      </div>
    );
  }

  return (
    <div>
      <svg
        className="block h-18 w-full overflow-visible"
        viewBox="0 0 600 90"
        preserveAspectRatio="none"
        role="img"
        aria-label={label}
      >
        <defs>
          <linearGradient id={gradientId} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor="var(--color-fg)" stopOpacity="0.12" />
            <stop offset="100%" stopColor="var(--color-fg)" stopOpacity="0" />
          </linearGradient>
        </defs>
        <line
          x1="0"
          y1="30"
          x2="600"
          y2="30"
          className="stroke-border/60"
          strokeWidth="1"
          strokeDasharray="3 3"
          vectorEffect="non-scaling-stroke"
        />
        <line
          x1="0"
          y1="60"
          x2="600"
          y2="60"
          className="stroke-border/60"
          strokeWidth="1"
          strokeDasharray="3 3"
          vectorEffect="non-scaling-stroke"
        />
        <path fill={`url(#${gradientId})`} stroke="none" d={chart.area} />
        <path className="fill-none stroke-fg-2 stroke-[1.5] [vector-effect:non-scaling-stroke]" d={chart.path} />
      </svg>
      <div className="mt-2 flex items-center justify-between border-t border-border/60 pt-1.5 font-mono text-[10.5px] tabular-nums text-faint">
        <span>
          min {chart.min_label}
          {unit}
        </span>
        <span>
          max {chart.max_label}
          {unit}
        </span>
      </div>
    </div>
  );
}

function Meter({ percent, label }: { percent: number; label: string }) {
  const clamped = Math.min(100, Math.max(0, percent));
  return (
    <div className="mt-3 h-1 overflow-hidden rounded-full bg-surface-3" role="img" aria-label={label}>
      <span
        className="block h-full rounded-full bg-fg-2 transition-[width] duration-300 ease-quiet"
        style={{ width: `${clamped}%` }}
      />
    </div>
  );
}

function Stats({ summary }: { summary: Summary }) {
  const cell =
    "flex min-w-0 flex-col justify-between bg-bg p-4 transition-colors duration-[120ms] ease-quiet hover:bg-surface-2/40";
  const labelRow = "flex items-center justify-between gap-2 text-[11.5px] font-medium text-muted";
  const value = "mt-2 text-[22px] font-semibold leading-none tracking-[-0.03em] tabular-nums text-fg";
  const meta = "mt-1.5 truncate text-[11.5px] text-muted";

  return (
    <div className="grid grid-cols-4 gap-px overflow-hidden rounded-lg border border-border bg-border [@media(max-width:820px)]:grid-cols-2">
      <div className={cell}>
        <div>
          <div className={labelRow}>
            <span>Running</span>
            <Boxes className="size-3.5 text-faint" aria-hidden="true" />
          </div>
          <div className={value}>
            {summary.running}
            <span className="ml-1 text-[13px] font-normal tracking-normal text-muted">/ {summary.total}</span>
          </div>
        </div>
        <div className={meta}>
          {summary.asleep} asleep
          {summary.failed > 0 ? <span className="text-red"> · {summary.failed} failed</span> : null}
          {summary.unconfigured > 0 ? ` · ${summary.unconfigured} unconfigured` : ""}
        </div>
      </div>

      <div className={cell}>
        <div>
          <div className={labelRow}>
            <span>Memory</span>
            <Activity className="size-3.5 text-faint" aria-hidden="true" />
          </div>
          <div className={value}>{summary.memory_percent}</div>
          <div className={meta}>
            {summary.memory_used} of {summary.memory_total}
          </div>
        </div>
        <Meter percent={summary.memory_bar_percent} label={`Memory in use ${summary.memory_percent}`} />
      </div>

      <div className={cell}>
        <div>
          <div className={labelRow}>
            <span>Load (1m)</span>
            <Cpu className="size-3.5 text-faint" aria-hidden="true" />
          </div>
          <div className={value}>{summary.load_one}</div>
          <div className={meta}>
            {summary.load_five} / {summary.load_fifteen} · 5m / 15m
          </div>
        </div>
        <Meter percent={summary.load_percent} label={`One minute load average ${summary.load_one}`} />
      </div>

      <div className={cell}>
        <div>
          <div className={labelRow}>
            <span>Edge traffic</span>
            <Globe className="size-3.5 text-faint" aria-hidden="true" />
          </div>
          <div className={value}>{summary.active_connections}</div>
        </div>
        <div className={meta}>
          {summary.has_nginx
            ? `${summary.requests_window} req · ${summary.window_minutes}`
            : "status endpoint unreachable"}
        </div>
      </div>
    </div>
  );
}

function Attention({ rows, total, canOperate }: { rows: WorkloadRow[]; total: number; canOperate: boolean }) {
  const retry = useRetry();
  const failure = retry.error instanceof ApiError ? retry.error.message : null;
  const retryingName = retry.isPending ? retry.variables : null;

  if (total === 0) {
    return (
      <EmptyState
        title="No apps yet"
        icon={<Boxes aria-hidden="true" className="size-6" />}
        hint="Create a deployment to run your first app."
        action={
          <Button variant="primary" asChild>
            <Link to="/deployments/new">
              <Plus aria-hidden="true" />
              New deployment
            </Link>
          </Button>
        }
      />
    );
  }

  if (rows.length === 0) {
    return (
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-border bg-bg px-4 py-3">
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
          <StatusDot lifecycle="running">
            <span className="text-[13px] font-medium text-fg">
              {total === 1 ? "App is healthy" : `All ${total} apps healthy`}
            </span>
          </StatusDot>
          <span className="text-[12px] text-muted">No incidents or pending actions.</span>
        </div>
        <Button variant="ghost" size="sm" className="h-7 gap-1 px-2 text-[12px] text-muted hover:text-fg" asChild>
          <Link to="/apps">
            View apps
            <ArrowRight className="size-3.5" aria-hidden="true" />
          </Link>
        </Button>
      </div>
    );
  }

  return (
    <section>
      <SectionHeader title="Needs attention" count={rows.length} />
      {failure ? (
        <p
          className="mb-3 rounded-lg border border-border bg-surface-2/60 px-3.5 py-2.5 text-[12px] text-red"
          role="alert"
        >
          {failure}
        </p>
      ) : null}
      <div className={`overflow-hidden rounded-lg border border-border bg-bg ${tableWrapClass}`}>
        <Table>
          <TableHeader>
            <TableRow>
              <TableHead>App</TableHead>
              <TableHead>State</TableHead>
              <TableHead>Next step</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {rows.map((row) => {
              const isRowRetrying = retryingName === row.name;
              return (
                <TableRow key={row.name}>
                  <TableCell data-label="App">
                    <Link
                      to="/apps/$name"
                      params={{ name: row.name }}
                      className="font-mono text-[12px] font-medium text-fg hover:underline"
                    >
                      {row.name}
                    </Link>
                  </TableCell>
                  <TableCell data-label="State">
                    <StatusDot lifecycle={row.lifecycle} />
                    {row.detail ? <span className="mt-0.5 block text-[11.5px] text-muted">{row.detail}</span> : null}
                  </TableCell>
                  <TableCell data-label="Next step" className="text-muted">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <span className="text-[12.5px]">{row.remedy}</span>
                      {canOperate ? (
                        <Button
                          type="button"
                          size="sm"
                          disabled={retry.isPending}
                          onClick={() => retry.mutate(row.name)}
                        >
                          {isRowRetrying ? (
                            <LoaderCircle aria-hidden="true" className="size-3.5 motion-safe:animate-spin" />
                          ) : (
                            <RotateCw aria-hidden="true" className="size-3.5" />
                          )}
                          Retry
                        </Button>
                      ) : null}
                    </div>
                  </TableCell>
                </TableRow>
              );
            })}
          </TableBody>
        </Table>
      </div>
    </section>
  );
}

export function DashboardPage() {
  const session = useSession();
  const dashboard = useDashboard();
  const canOperate = session.data?.can_operate ?? false;

  if (dashboard.isPending) {
    return <DashboardSkeleton />;
  }
  if (dashboard.isError) {
    const message = dashboard.error instanceof ApiError ? dashboard.error.message : "Could not read node health.";
    return <RetryEmpty message={message} onRetry={() => void dashboard.refetch()} />;
  }

  const { summary, attention, attention_total, unmanaged } = dashboard.data;

  const charts = [
    {
      title: "Memory in use",
      meta: summary.has_history ? `${summary.samples} samples · ${summary.window_minutes}` : "collecting...",
      label: "Memory usage over recent samples",
      chart: summary.memory_chart,
      empty: "First readings appear within a few seconds.",
      unit: "%" as const,
    },
    {
      title: "Requests at the edge",
      meta: summary.has_nginx ? `nginx · ${summary.samples} samples` : "endpoint unreachable",
      chart: summary.requests_chart,
      label: "Requests per sample over recent samples",
      empty: "Waiting for traffic. Counts come from the web server.",
      unit: "" as const,
    },
  ];

  return (
    <div className="flex flex-col gap-6">
      <PageHead>
        <div>
          <h1>Dashboard</h1>
          <PageSub>Node health on one screen. Open an app to inspect state and logs.</PageSub>
        </div>
        {canOperate ? (
          <PageActions>
            <Button variant="primary" asChild>
              <Link to="/deployments/new">
                <Plus aria-hidden="true" />
                New deployment
              </Link>
            </Button>
          </PageActions>
        ) : null}
      </PageHead>

      <Stats summary={summary} />

      <div className="grid grid-cols-2 gap-4 [@media(max-width:820px)]:grid-cols-1">
        {charts.map((card) => (
          <section key={card.title} className="flex flex-col rounded-lg border border-border bg-bg p-4">
            <div className="mb-3 flex items-baseline justify-between gap-2">
              <h2 className="m-0 text-[12.5px] font-medium text-fg">{card.title}</h2>
              <span className="truncate font-mono text-[11px] text-muted">{card.meta}</span>
            </div>
            <div className="mt-auto">
              <Spark chart={card.chart} label={card.label} empty={card.empty} unit={card.unit} />
            </div>
          </section>
        ))}
      </div>

      <Attention rows={attention} total={attention_total} canOperate={canOperate} />

      <RecentActivity />

      {unmanaged.length > 0 ? (
        <section>
          <SectionHeader title="Unmanaged units" count={unmanaged.length} />
          <div className="rounded-lg border border-border bg-bg p-4">
            <p className="m-0 text-[12px] text-muted">
              Running on this node without a declaration in <code className="font-mono text-fg-2">apps.yaml</code>. Stop
              and remove them on the node, or declare them to bring them under management.
            </p>
            <ul className="m-0 mt-3 flex list-none flex-wrap gap-1.5 p-0">
              {unmanaged.map((unit) => (
                <li
                  key={unit}
                  className="inline-flex items-center gap-1.5 rounded-control border border-border bg-surface-2/60 px-2 py-0.5 font-mono text-[11.5px] text-fg-2"
                >
                  <Terminal className="size-3 text-faint" aria-hidden="true" />
                  {unit}
                </li>
              ))}
            </ul>
          </div>
        </section>
      ) : null}
    </div>
  );
}
