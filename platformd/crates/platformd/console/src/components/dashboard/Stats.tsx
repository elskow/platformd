import { useId } from "react";
import { Activity, Boxes, Cpu, Globe } from "lucide-react";

import type { Chart, Summary } from "@/api/client";

export function Spark({
  chart,
  label,
  empty,
  unit,
}: {
  chart: Chart;
  label: string;
  empty: string;
  unit?: "%" | "";
}) {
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
      <div className="mt-2 flex items-center justify-between border-t border-border/60 pt-1.5 font-mono text-[11px] tabular-nums text-faint">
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

export function DashboardStats({ summary }: { summary: Summary }) {
  const cell =
    "flex min-w-0 flex-col justify-between bg-bg p-4 transition-colors duration-[120ms] ease-quiet hover:bg-surface-2/40";
  const labelRow = "flex items-center justify-between gap-2 text-[12px] font-medium text-muted";
  const value = "mt-2 text-[22px] font-semibold leading-none tracking-[-0.03em] tabular-nums text-fg";
  const meta = "mt-1.5 truncate text-[12px] text-muted";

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
