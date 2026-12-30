import type { Icon } from "@phosphor-icons/react";
import type { ReactNode } from "react";

import { cn } from "@/lib/utils";

export function StatStrip({
  cols = 3,
  className,
  children,
}: {
  cols?: 3 | 4;
  className?: string;
  children: ReactNode;
}) {
  return (
    <div
      className={cn(
        "grid gap-px overflow-hidden rounded-card border border-border bg-border",
        cols === 4
          ? "grid-cols-4 [@media(max-width:820px)]:grid-cols-2"
          : "grid-cols-3 [@media(max-width:820px)]:grid-cols-1",
        className,
      )}
    >
      {children}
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

export function StatCell({
  label,
  value,
  detail,
  detailTitle,
  icon: IconComp,
  tone = "default",
  meter,
}: {
  label: string;
  value: ReactNode;
  detail: ReactNode;
  detailTitle?: string;
  icon: Icon;
  tone?: "default" | "danger";
  meter?: {
    percent: number;
    label: string;
  };
}) {
  return (
    <section className="flex min-w-0 flex-col justify-between bg-surface p-4 transition-colors duration-150 ease-quiet hover:bg-surface-2/30 sm:p-5">
      <div>
        <div className="flex items-center justify-between gap-2">
          <span className="text-[12px] font-medium text-muted">{label}</span>
          <IconComp
            aria-hidden="true"
            className={cn("size-4 shrink-0", tone === "danger" ? "text-red" : "text-faint")}
          />
        </div>

        <div
          className={cn(
            "mt-2 text-[24px] font-semibold leading-none tracking-[-0.03em] tabular-nums",
            tone === "danger" ? "text-red" : "text-fg",
          )}
        >
          {value}
        </div>

        <div className="mt-2 min-h-4 truncate text-[12px] text-muted" title={detailTitle}>
          {detail}
        </div>
      </div>

      {meter ? <Meter percent={meter.percent} label={meter.label} /> : null}
    </section>
  );
}
