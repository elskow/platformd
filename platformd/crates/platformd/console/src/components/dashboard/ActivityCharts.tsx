import { useState } from "react";

import type { Summary } from "@/api/client";
import { memoryVerdict, trafficVerdict } from "@/components/dashboard/chart-helpers";
import { Spark } from "@/components/dashboard/Stats";
import { Badge } from "@/components/ui/badge";
import { Card, CardContent } from "@/components/ui/card";
import { SegmentedFilter } from "@/components/ui/filter-bar";

const RANGE_OPTIONS = [
  { id: 15 as const, label: "15m" },
  { id: 60 as const, label: "1h" },
  { id: null, label: "All" },
] as const;

export function ActivityCharts({ summary }: { summary: Summary }) {
  const [rangeMinutes, setRangeMinutes] = useState<15 | 60 | null>(null);
  const [hoveredAt, setHoveredAt] = useState<number | null>(null);

  const mem = memoryVerdict(summary.memory_bar_percent);
  const traffic = trafficVerdict(summary.requests_window, summary.has_nginx);

  const memBarColor =
    summary.memory_bar_percent >= 90
      ? "bg-red"
      : summary.memory_bar_percent >= 80
        ? "bg-amber"
        : "bg-fg-2";

  const memoryFallback = (
    <div className="flex flex-col gap-3 rounded-control border border-border bg-bg/60 p-4">
      <div className="flex items-baseline justify-between gap-2">
        <span className="text-[12px] font-medium text-fg-2">Live capacity</span>
        <span className="font-mono text-[11.5px] tabular-nums text-muted">
          {summary.memory_used} / {summary.memory_total}
        </span>
      </div>
      <div
        className="h-2 overflow-hidden rounded-full bg-surface-3"
        role="img"
        aria-label={`Memory usage: ${summary.memory_percent}`}
      >
        <span
          className={`block h-full rounded-full transition-[width] duration-300 ease-quiet ${memBarColor}`}
          style={{ width: `${Math.min(100, Math.max(0, summary.memory_bar_percent))}%` }}
        />
      </div>
      <div className="flex flex-wrap items-center justify-between gap-2 text-[11.5px] text-muted">
        <span>{summary.swap_total ? `zram ${summary.swap_used ?? "0 MiB"} / ${summary.swap_total}` : "No swap active"}</span>
        <span className="text-faint">Trend curve appears after 2 readings.</span>
      </div>
    </div>
  );

  const trafficFallback = (
    <div className="flex flex-col justify-between gap-3 rounded-control border border-border bg-bg/60 p-4">
      <div className="flex items-baseline justify-between gap-2">
        <span className="text-[12px] font-medium text-fg-2">Active connections</span>
        <span className="font-mono text-[18px] font-semibold leading-none tabular-nums text-fg">
          {summary.active_connections}
        </span>
      </div>
      <p className="m-0 text-[12px] leading-relaxed text-muted">
        {summary.has_nginx
          ? "Nginx proxy is live — the traffic curve will populate as requests arrive."
          : "Nginx request metrics are not enabled on this node."}
      </p>
    </div>
  );

  return (
    <section aria-label="Server activity" className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <span className="text-[12px] text-muted">
          Hover either chart to inspect synced timestamps
        </span>
        <SegmentedFilter
          ariaLabel="Chart time range"
          size="sm"
          options={RANGE_OPTIONS}
          value={rangeMinutes}
          onValueChange={setRangeMinutes}
        />
      </div>

      <div className="grid grid-cols-2 gap-4 [@media(max-width:820px)]:grid-cols-1">
        <Card className="flex min-w-0 flex-col">
          <CardContent className="flex flex-1 flex-col">
            <div className="mb-4 flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-2">
                <h2 className="m-0 text-[13px] font-semibold text-fg">Memory usage</h2>
                <Badge variant={mem.tone}>{mem.label}</Badge>
              </div>
              <span className="shrink-0 font-mono text-[11.5px] tabular-nums text-muted">
                {summary.memory_percent} · {summary.memory_used} / {summary.memory_total}
              </span>
            </div>

            <div className="mt-auto">
              <Spark
                chart={summary.memory_chart}
                label="Memory usage over time"
                empty="Memory readings will appear here shortly."
                unit="%"
                rangeMinutes={rangeMinutes}
                hoveredAt={hoveredAt}
                onHoverAt={setHoveredAt}
                strokeClass={mem.strokeClass}
                fillColor={mem.fillColor}
                cautionThreshold={80}
                fallback={memoryFallback}
              />
            </div>
          </CardContent>
        </Card>

        <Card className="flex min-w-0 flex-col">
          <CardContent className="flex flex-1 flex-col">
            <div className="mb-4 flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-2">
                <h2 className="m-0 text-[13px] font-semibold text-fg">Incoming requests</h2>
                <Badge variant={traffic.tone}>{traffic.label}</Badge>
              </div>
              <span className="shrink-0 font-mono text-[11.5px] tabular-nums text-muted">
                {summary.has_nginx ? `${summary.requests_window} req · ${summary.window_minutes}` : "Nginx off"}
              </span>
            </div>

            <div className="mt-auto">
              <Spark
                chart={summary.requests_chart}
                label="Incoming requests over time"
                empty="Waiting for incoming requests."
                rangeMinutes={rangeMinutes}
                hoveredAt={hoveredAt}
                onHoverAt={setHoveredAt}
                fallback={trafficFallback}
              />
            </div>
          </CardContent>
        </Card>
      </div>
    </section>
  );
}
