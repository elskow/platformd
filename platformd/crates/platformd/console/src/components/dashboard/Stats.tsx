import { useId, useMemo, useRef, type PointerEvent, type ReactNode } from "react";
import { Activity, Boxes, Cpu, Globe, type LucideIcon } from "lucide-react";

import type { Chart, ChartPoint, Summary } from "@/api/client";
import { timeAgo } from "@/lib/time";

const VIEW_W = 600;
const VIEW_H = 90;
const PAD_Y = 6;

function formatPointValue(value: number, unit: "%" | ""): string {
  const rounded = Math.abs(Math.round(value) - value) < 0.05 ? value.toFixed(0) : value.toFixed(1);
  return `${rounded}${unit}`;
}

function formatClock(unixSeconds: number): string {
  const date = new Date(unixSeconds * 1000);
  return date.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" });
}

function Spark({
  chart,
  label,
  empty,
  unit = "",
  rangeMinutes = null,
  hoveredAt = null,
  onHoverAt,
}: {
  chart: Chart;
  label: string;
  empty: string;
  unit?: "%" | "";
  rangeMinutes?: 15 | 60 | null;
  hoveredAt?: number | null;
  onHoverAt?: (at: number | null) => void;
}) {
  const gradientId = `spark-${useId().replace(/:/g, "")}`;
  const svgRef = useRef<SVGSVGElement | null>(null);

  const series = useMemo<ChartPoint[]>(() => {
    const raw = chart.points ?? [];
    if (raw.length === 0) return [];
    if (rangeMinutes === null) return raw;
    const newest = raw[raw.length - 1]?.at ?? 0;
    const cutoff = newest - rangeMinutes * 60;
    const sliced = raw.filter((pt) => pt.at >= cutoff);
    return sliced.length >= 2 ? sliced : raw;
  }, [chart.points, rangeMinutes]);

  const geometry = useMemo(() => {
    if (series.length < 2) return null;
    const values = series.map((p) => p.value);
    const rawMin = Math.min(...values);
    const rawMax = Math.max(...values);
    const avg = values.reduce((acc, v) => acc + v, 0) / values.length;

    let min = rawMin;
    let max = rawMax;
    if (unit === "%") {
      const pad = Math.max(1, (rawMax - rawMin) * 0.25);
      min = Math.max(0, rawMin - pad);
      max = Math.min(100, rawMax + pad);
    } else {
      min = 0;
      max = Math.max(1, rawMax * 1.1);
    }
    const span = Math.max(0.0001, max - min);
    const usableH = VIEW_H - PAD_Y * 2;
    const step = VIEW_W / (series.length - 1);

    const coords = series.map((point, index) => ({
      point,
      x: index * step,
      y: VIEW_H - PAD_Y - ((point.value - min) / span) * usableH,
    }));

    const path = coords
      .map((c, idx) => `${idx === 0 ? "M" : "L"}${c.x.toFixed(1)},${c.y.toFixed(1)}`)
      .join(" ");
    const area = `${path} L${VIEW_W},${VIEW_H} L0,${VIEW_H} Z`;
    return { coords, path, area, min, max, rawMin, rawMax, avg };
  }, [series, unit]);

  if (!chart.has_data) {
    return (
      <div className="flex h-24 items-center justify-center rounded-md border border-dashed border-border bg-surface-2/30 px-4 text-center">
        <p className="m-0 max-w-xs text-xs leading-relaxed text-muted">{empty}</p>
      </div>
    );
  }

  let activeIndex = -1;
  if (geometry && hoveredAt !== null) {
    let bestDist = Number.POSITIVE_INFINITY;
    for (let i = 0; i < geometry.coords.length; i += 1) {
      const dist = Math.abs(geometry.coords[i]!.point.at - hoveredAt);
      if (dist < bestDist) {
        bestDist = dist;
        activeIndex = i;
      }
    }
  }
  const activeCoord = geometry && activeIndex >= 0 ? geometry.coords[activeIndex] ?? null : null;

  const handlePointer = (event: PointerEvent<SVGSVGElement>) => {
    if (!geometry || !onHoverAt || !svgRef.current) return;
    const rect = svgRef.current.getBoundingClientRect();
    if (rect.width <= 0) return;
    const ratio = Math.min(1, Math.max(0, (event.clientX - rect.left) / rect.width));
    const idx = Math.round(ratio * (geometry.coords.length - 1));
    const target = geometry.coords[idx];
    if (target) onHoverAt(target.point.at);
  };

  const renderPath = geometry?.path ?? chart.path;
  const renderArea = geometry?.area ?? chart.area;
  const minLabel = geometry ? formatPointValue(geometry.rawMin, unit) : `${chart.min_label}${unit}`;
  const maxLabel = geometry ? formatPointValue(geometry.rawMax, unit) : `${chart.max_label}${unit}`;
  const avgLabel = geometry ? formatPointValue(geometry.avg, unit) : null;
  const tooltipAlignRight = activeCoord ? activeCoord.x > VIEW_W * 0.65 : false;

  return (
    <div className="min-w-0">
      <div className="relative select-none">
        <svg
          ref={svgRef}
          className="block h-28 w-full cursor-crosshair overflow-visible touch-pan-y"
          viewBox={`0 0 ${VIEW_W} ${VIEW_H}`}
          preserveAspectRatio="none"
          role="img"
          aria-label={label}
          onPointerMove={handlePointer}
          onPointerDown={handlePointer}
          onPointerLeave={() => onHoverAt?.(null)}
        >
          <defs>
            <linearGradient id={gradientId} x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor="var(--color-fg)" stopOpacity="0.13" />
              <stop offset="100%" stopColor="var(--color-fg)" stopOpacity="0.01" />
            </linearGradient>
          </defs>

          {[15, 45, 75].map((y) => (
            <line
              key={y}
              x1="0"
              y1={y}
              x2={VIEW_W}
              y2={y}
              className="stroke-border/60"
              strokeWidth="1"
              strokeDasharray="3 5"
              vectorEffect="non-scaling-stroke"
            />
          ))}

          <path d={renderArea} fill={`url(#${gradientId})`} stroke="none" />

          <path
            d={renderPath}
            fill="none"
            className="stroke-fg-2"
            strokeWidth="1.8"
            strokeLinecap="round"
            strokeLinejoin="round"
            vectorEffect="non-scaling-stroke"
          />

          {activeCoord ? (
            <line
              x1={activeCoord.x}
              y1="0"
              x2={activeCoord.x}
              y2={VIEW_H}
              className="stroke-fg/35"
              strokeWidth="1"
              strokeDasharray="2 3"
              vectorEffect="non-scaling-stroke"
            />
          ) : null}
        </svg>

        {activeCoord ? (
          <>
            <span
              aria-hidden="true"
              style={{
                left: `${(activeCoord.x / VIEW_W) * 100}%`,
                top: `${(activeCoord.y / VIEW_H) * 100}%`,
              }}
              className="pointer-events-none absolute size-2.5 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-bg bg-fg shadow-sm"
            />
            <div
              role="tooltip"
              style={{
                left: `${(activeCoord.x / VIEW_W) * 100}%`,
              }}
              className={`pointer-events-none absolute -top-1 z-10 min-w-[8.5rem] rounded-md border border-border bg-surface/95 px-2.5 py-1.5 text-[11px] shadow-md backdrop-blur-sm ${
                tooltipAlignRight ? "-translate-x-full" : "translate-x-2"
              }`}
            >
              <div className="flex items-baseline justify-between gap-3">
                <span className="font-mono text-[12px] font-semibold tabular-nums text-fg">
                  {formatPointValue(activeCoord.point.value, unit)}
                </span>
                {activeCoord.point.detail ? (
                  <span className="font-mono text-[10.5px] text-muted">{activeCoord.point.detail}</span>
                ) : null}
              </div>
              <div className="mt-0.5 flex items-center justify-between gap-2 font-mono text-[10px] text-faint">
                <span>{formatClock(activeCoord.point.at)}</span>
                <span>{timeAgo(activeCoord.point.at)}</span>
              </div>
            </div>
          </>
        ) : null}
      </div>

      <div className="mt-2 flex items-center justify-between border-t border-border/60 pt-2 text-[11px] tabular-nums text-muted">
        <span>
          <span className="text-faint">Min </span>
          {minLabel}
        </span>

        {avgLabel ? (
          <span>
            <span className="text-faint">Avg </span>
            {avgLabel}
          </span>
        ) : null}

        <span>
          <span className="text-faint">Max </span>
          {maxLabel}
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
        detail={
          summary.swap_total
            ? `${summary.memory_used} of ${summary.memory_total} · zram ${summary.swap_used ?? "0 MiB"} / ${summary.swap_total}`
            : `${summary.memory_used} of ${summary.memory_total}`
        }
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
