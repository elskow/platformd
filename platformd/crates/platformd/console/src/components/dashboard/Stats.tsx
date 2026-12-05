import { useId, type ReactNode } from "react";
import { Activity, Boxes, Cpu, Globe, type LucideIcon } from "lucide-react";

import type { Chart, Summary } from "@/api/client";

function Spark({ chart, label, empty, unit = "" }: { chart: Chart; label: string; empty: string; unit?: "%" | "" }) {
  const gradientId = `spark-${useId().replace(/:/g, "")}`;

  if (!chart.has_data) {
    return (
      <div className="flex h-24 items-center justify-center rounded-md border border-dashed border-border bg-surface-2/30 px-4 text-center">
        <p className="m-0 max-w-xs text-xs leading-relaxed text-muted">{empty}</p>
      </div>
    );
  }

  return (
    <div className="min-w-0">
      <svg
        className="block h-24 w-full overflow-visible"
        viewBox="0 0 600 90"
        preserveAspectRatio="none"
        role="img"
        aria-label={label}
      >
        <defs>
          <linearGradient id={gradientId} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor="var(--color-fg)" stopOpacity="0.13" />
            <stop offset="100%" stopColor="var(--color-fg)" stopOpacity="0.01" />
          </linearGradient>
        </defs>

        {/* Chart grid */}
        {[15, 45, 75].map((y) => (
          <line
            key={y}
            x1="0"
            y1={y}
            x2="600"
            y2={y}
            className="stroke-border/60"
            strokeWidth="1"
            strokeDasharray="3 5"
            vectorEffect="non-scaling-stroke"
          />
        ))}

        {/* Chart area */}
        <path d={chart.area} fill={`url(#${gradientId})`} stroke="none" />

        {/* Chart line */}
        <path
          d={chart.path}
          fill="none"
          className="stroke-fg-2"
          strokeWidth="1.8"
          strokeLinecap="round"
          strokeLinejoin="round"
          vectorEffect="non-scaling-stroke"
        />
      </svg>

      <div className="mt-2 flex items-center justify-between border-t border-border/60 pt-2 text-[11px] tabular-nums text-muted">
        <span>
          <span className="text-faint">Min </span>
          {chart.min_label}
          {unit}
        </span>

        <span>
          <span className="text-faint">Max </span>
          {chart.max_label}
          {unit}
        </span>
      </div>
    </div>
  );
}

function Meter({ percent, label }: { percent: number; label: string }) {
  const clamped = Number.isFinite(percent) ? Math.min(100, Math.max(0, percent)) : 0;

  return (
    <div className="mt-3 h-1.5 overflow-hidden rounded-full bg-surface-3" role="img" aria-label={label}>
      <span
        className="block h-full rounded-full bg-fg-2 transition-[width] duration-300 ease-quiet"
        style={{ width: `${clamped}%` }}
      />
    </div>
  );
}

function StatCard({
  label,
  value,
  detail,
  icon: Icon,
  meter,
}: {
  label: string;
  value: ReactNode;
  detail: ReactNode;
  icon: LucideIcon;
  meter?: {
    percent: number;
    label: string;
  };
}) {
  return (
    <section className="flex min-w-0 flex-col justify-between bg-bg p-4 transition-colors duration-[120ms] ease-quiet hover:bg-surface-2/40">
      <div>
        <div className="flex items-center justify-between gap-2">
          <span className="text-xs font-medium text-muted">{label}</span>

          <Icon className="size-4 shrink-0 text-faint" strokeWidth={1.7} aria-hidden="true" />
        </div>

        <div className="mt-2 text-[25px] font-semibold leading-none tracking-[-0.035em] tabular-nums text-fg">
          {value}
        </div>

        <div className="mt-2 min-h-4 truncate text-xs text-muted">{detail}</div>
      </div>

      {meter ? <Meter percent={meter.percent} label={meter.label} /> : null}
    </section>
  );
}

export function DashboardStats({ summary }: { summary: Summary }) {
  const appDetails = [
    summary.asleep > 0 ? `${summary.asleep} not running` : null,
    summary.failed > 0 ? `${summary.failed} failed` : null,
    summary.unconfigured > 0 ? `${summary.unconfigured} unconfigured` : null,
  ].filter(Boolean);

  return (
    <div className="grid grid-cols-4 gap-px overflow-hidden rounded-lg border border-border bg-border [@media(max-width:820px)]:grid-cols-2">
      <StatCard
        label="Active apps"
        icon={Boxes}
        value={
          <>
            {summary.running}
            <span className="ml-1 text-sm font-normal tracking-normal text-muted">/ {summary.total}</span>
          </>
        }
        detail={appDetails.length > 0 ? appDetails.join(" · ") : "All apps running"}
      />

      <StatCard
        label="Memory usage"
        icon={Activity}
        value={summary.memory_percent}
        detail={`${summary.memory_used} of ${summary.memory_total}`}
        meter={{
          percent: summary.memory_bar_percent,
          label: `Memory usage: ${summary.memory_percent}`,
        }}
      />

      <StatCard
        label="System load"
        icon={Cpu}
        value={summary.load_one}
        detail={`${summary.load_five} (5m) · ${summary.load_fifteen} (15m)`}
      />

      <StatCard
        label="Active connections"
        icon={Globe}
        value={summary.active_connections}
        detail={
          summary.has_nginx
            ? `${summary.requests_window} requests · ${summary.window_minutes}`
            : "Request data unavailable"
        }
      />
    </div>
  );
}

export { Spark };
