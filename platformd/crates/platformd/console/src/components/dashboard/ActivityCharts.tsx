import { useState } from "react";

import type { Summary } from "@/api/client";
import { Spark } from "@/components/dashboard/Stats";

export function ActivityCharts({ summary }: { summary: Summary }) {
  const [rangeMinutes, setRangeMinutes] = useState<15 | 60 | null>(null);
  const [hoveredAt, setHoveredAt] = useState<number | null>(null);

  const charts = [
    {
      title: "Memory usage",
      meta: summary.has_history ? `Last ${summary.window_minutes}` : "Collecting readings…",
      label: "Memory usage over time",
      chart: summary.memory_chart,
      empty: "Memory readings will appear here shortly.",
      unit: "%" as const,
    },
    {
      title: "Incoming requests",
      meta: summary.has_nginx ? `Last ${summary.window_minutes}` : "Request data unavailable",
      label: "Incoming requests over time",
      chart: summary.requests_chart,
      empty: "Waiting for incoming requests.",
      unit: "" as const,
    },
  ];

  return (
    <section aria-label="Server activity" className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <span className="text-[11.5px] font-medium text-muted">
          Hover either chart to inspect synced timestamps
        </span>
        <div
          role="group"
          aria-label="Chart time range"
          className="inline-flex items-center rounded-control border border-border bg-bg p-0.5 text-[11px] font-mono"
        >
          {([
            { value: 15, label: "15m" },
            { value: 60, label: "1h" },
            { value: null, label: "All" },
          ] as const).map((option) => (
            <button
              key={option.label}
              type="button"
              aria-pressed={rangeMinutes === option.value}
              onClick={() => setRangeMinutes(option.value)}
              className={`cursor-pointer rounded-[4px] px-2 py-0.5 transition-colors ${
                rangeMinutes === option.value
                  ? "bg-surface-2 font-medium text-fg"
                  : "bg-transparent text-muted hover:text-fg"
              }`}
            >
              {option.label}
            </button>
          ))}
        </div>
      </div>

      <div className="grid grid-cols-2 gap-4 [@media(max-width:820px)]:grid-cols-1">
        {charts.map((card) => (
          <section key={card.title} className="flex min-w-0 flex-col rounded-lg border border-border bg-bg p-4">
            <div className="mb-4 flex items-center justify-between gap-3">
              <h2 className="m-0 text-[13px] font-semibold text-fg">{card.title}</h2>
              <span className="shrink-0 font-mono text-[11px] text-muted">{card.meta}</span>
            </div>

            <div className="mt-auto">
              <Spark
                chart={card.chart}
                label={card.label}
                empty={card.empty}
                unit={card.unit}
                rangeMinutes={rangeMinutes}
                hoveredAt={hoveredAt}
                onHoverAt={setHoveredAt}
              />
            </div>
          </section>
        ))}
      </div>
    </section>
  );
}
