import { useId, useMemo, useRef, type PointerEvent, type ReactNode } from "react";
import { Cpu, Cube, Globe, Pulse } from "@phosphor-icons/react";

import type { Chart, ChartPoint, Summary } from "@/api/client";
import { formatShortClock } from "@/components/dashboard/chart-helpers";
import { StatCell, StatStrip } from "@/components/ui/stat-strip";
import { timeAgo } from "@/lib/time";

const VIEW_W = 600;
const VIEW_H = 104;
const PAD_Y = 8;

function formatPointValue(value: number, unit: "%" | ""): string {
  const rounded = Math.abs(Math.round(value) - value) < 0.05 ? value.toFixed(0) : value.toFixed(1);
  return `${rounded}${unit}`;
}

function formatAxisTick(value: number, unit: "%" | ""): string {
  return unit === "%" ? `${Math.round(value)}%` : String(Math.round(value));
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
  strokeClass = "stroke-fg-2",
  fillColor = "var(--color-fg)",
  cautionThreshold,
  fallback,
}: {
  chart: Chart;
  label: string;
  empty: string;
  unit?: "%" | "";
  rangeMinutes?: 15 | 60 | null;
  hoveredAt?: number | null;
  onHoverAt?: (at: number | null) => void;
  strokeClass?: string;
  fillColor?: string;
  cautionThreshold?: number;
  fallback?: ReactNode;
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
      const pad = Math.max(2, (rawMax - rawMin) * 0.25);
      min = Math.max(0, rawMin - pad);
      max = Math.min(100, rawMax + pad);
      if (cautionThreshold !== undefined && rawMax >= cautionThreshold - 22) {
        max = Math.min(100, Math.max(max, cautionThreshold + 6));
      }
    } else {
      min = 0;
      max = Math.max(1, rawMax * 1.15);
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

    const thresholdY =
      cautionThreshold !== undefined && cautionThreshold >= min && cautionThreshold <= max
        ? VIEW_H - PAD_Y - ((cautionThreshold - min) / span) * usableH
        : null;

    const midVal = (min + max) / 2;
    const startAt = series[0]?.at ?? null;
    const midAt = series[Math.floor(series.length / 2)]?.at ?? null;

    return {
      coords,
      path,
      area,
      min,
      max,
      midVal,
      rawMin,
      rawMax,
      avg,
      thresholdY,
      startAt,
      midAt,
    };
  }, [cautionThreshold, series, unit]);

  if (!chart.has_data || !geometry) {
    if (fallback) return <>{fallback}</>;
    return (
      <div className="flex h-28 items-center justify-center rounded-control border border-border bg-bg/60 px-4 text-center">
        <p className="m-0 max-w-xs text-[12px] leading-relaxed text-muted">{empty}</p>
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

  const renderPath = geometry.path;
  const renderArea = geometry.area;
  const minLabel = formatPointValue(geometry.rawMin, unit);
  const maxLabel = formatPointValue(geometry.rawMax, unit);
  const avgLabel = geometry ? formatPointValue(geometry.avg, unit) : null;
  const tooltipAlignRight = activeCoord ? activeCoord.x > VIEW_W * 0.62 : false;

  return (
    <div className="min-w-0">
      <div className="flex gap-2.5">
        {geometry ? (
          <div
            aria-hidden="true"
            className="flex h-28 w-9 shrink-0 flex-col justify-between py-0.5 text-right font-mono text-[11px] leading-none tabular-nums text-faint"
          >
            <span>{formatAxisTick(geometry.max, unit)}</span>
            <span>{formatAxisTick(geometry.midVal, unit)}</span>
            <span>{formatAxisTick(geometry.min, unit)}</span>
          </div>
        ) : null}

        <div className="relative min-w-0 flex-1 select-none">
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
                <stop offset="0%" stopColor={fillColor} stopOpacity="0.14" />
                <stop offset="100%" stopColor={fillColor} stopOpacity="0.01" />
              </linearGradient>
            </defs>

            {[PAD_Y, VIEW_H / 2, VIEW_H - PAD_Y].map((y) => (
              <line
                key={y}
                x1="0"
                y1={y}
                x2={VIEW_W}
                y2={y}
                className="stroke-border"
                strokeWidth="1"
                strokeDasharray="3 5"
                vectorEffect="non-scaling-stroke"
              />
            ))}

            {geometry?.thresholdY !== null && geometry?.thresholdY !== undefined ? (
              <line
                x1="0"
                y1={geometry.thresholdY}
                x2={VIEW_W}
                y2={geometry.thresholdY}
                className="stroke-amber/55"
                strokeWidth="1.2"
                strokeDasharray="4 4"
                vectorEffect="non-scaling-stroke"
              />
            ) : null}

            <path d={renderArea} fill={`url(#${gradientId})`} stroke="none" />

            <path
              d={renderPath}
              fill="none"
              className={strokeClass}
              strokeWidth="2"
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

          {geometry?.thresholdY !== null && geometry?.thresholdY !== undefined && cautionThreshold !== undefined ? (
            <span
              aria-hidden="true"
              style={{ top: `${(geometry.thresholdY / VIEW_H) * 100}%` }}
              className="pointer-events-none absolute right-0 -translate-y-full rounded-code bg-amber-soft px-1 py-px font-mono text-[11px] font-medium leading-none text-amber"
            >
              {cautionThreshold}% caution
            </span>
          ) : null}

          {activeCoord ? (
            <>
              <span
                aria-hidden="true"
                style={{
                  left: `${(activeCoord.x / VIEW_W) * 100}%`,
                  top: `${(activeCoord.y / VIEW_H) * 100}%`,
                }}
                className="pointer-events-none absolute size-2.5 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-surface bg-fg"
              />
              <div
                role="tooltip"
                style={{ left: `${(activeCoord.x / VIEW_W) * 100}%` }}
                className={`pointer-events-none absolute -top-1 z-10 min-w-[9.5rem] rounded-card border border-border-strong bg-surface px-2.5 py-1.5 text-[11px] shadow-pop ${
                  tooltipAlignRight ? "-translate-x-full" : "translate-x-2"
                }`}
              >
                <div className="flex items-baseline justify-between gap-3">
                  <span className="font-mono text-[12px] font-semibold tabular-nums text-fg">
                    {formatPointValue(activeCoord.point.value, unit)}
                  </span>
                  {activeCoord.point.detail ? (
                    <span className="font-mono text-[11px] text-muted">{activeCoord.point.detail}</span>
                  ) : null}
                </div>
                <div className="mt-0.5 font-mono text-[11px] text-faint">
                  {timeAgo(activeCoord.point.at)} · {formatClock(activeCoord.point.at)}
                </div>
              </div>
            </>
          ) : null}
        </div>
      </div>

      {geometry?.startAt && geometry.midAt ? (
        <div
          aria-hidden="true"
          className="mt-1.5 flex items-center justify-between pl-11 font-mono text-[11px] tabular-nums text-faint"
        >
          <span>{formatShortClock(geometry.startAt)}</span>
          <span>{formatShortClock(geometry.midAt)}</span>
          <span className="text-muted">Now</span>
        </div>
      ) : null}

      <div className="mt-2.5 flex items-center justify-between border-t border-border pt-2 text-[11px] tabular-nums text-muted">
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

export function DashboardStats({ summary }: { summary: Summary }) {
  const appDetails = [
    summary.asleep > 0 ? `${summary.asleep} not running` : null,
    summary.failed > 0 ? `${summary.failed} failed` : null,
    summary.unconfigured > 0 ? `${summary.unconfigured} unconfigured` : null,
  ].filter(Boolean);

  return (
    <StatStrip cols={4}>
      <StatCell
        label="Active apps"
        icon={Cube}
        value={
          <>
            {summary.running}
            <span className="ml-1 text-[14px] font-normal tracking-normal text-muted">/ {summary.total}</span>
          </>
        }
        detail={appDetails.length > 0 ? appDetails.join(" · ") : "All apps running"}
      />

      <StatCell
        label="Memory usage"
        icon={Pulse}
        value={summary.memory_percent}
        detail={(() => {
          const usedUnit = summary.memory_used.split(" ")[1];
          const totalUnit = summary.memory_total.split(" ")[1];
          const base =
            usedUnit && usedUnit === totalUnit
              ? `${summary.memory_used.split(" ")[0]} / ${summary.memory_total}`
              : `${summary.memory_used} / ${summary.memory_total}`;
          return summary.swap_total ? `${base} · zram ${summary.swap_used?.replace(" ", "") ?? "0"}` : base;
        })()}
        detailTitle={
          summary.swap_total
            ? `${summary.memory_used} of ${summary.memory_total} · zram ${summary.swap_used ?? "0 MiB"} / ${summary.swap_total}`
            : `${summary.memory_used} of ${summary.memory_total}`
        }
        meter={{
          percent: summary.memory_bar_percent,
          label: `Memory usage: ${summary.memory_percent}`,
        }}
      />

      <StatCell
        label="System load"
        icon={Cpu}
        value={summary.load_one}
        detail={`${summary.load_five} (5m) · ${summary.load_fifteen} (15m)`}
      />

      <StatCell
        label="Active connections"
        icon={Globe}
        value={summary.active_connections}
        detail={
          summary.has_nginx
            ? `${summary.requests_window} requests · ${summary.window_minutes}`
            : "Nginx metrics off"
        }
      />
    </StatStrip>
  );
}

export { Spark };
