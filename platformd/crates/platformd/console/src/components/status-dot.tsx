import type { ReactNode } from "react";

import { cn } from "@/lib/utils";

const stateColor: Record<string, string> = {
  running: "text-green",
  partial: "text-amber",
  unconfigured: "text-amber",
  waking: "text-amber",
  failed: "text-red",
  stopped: "text-muted",
  frozen: "text-muted",
  asleep: "text-muted",
};

export function StatusDot({
  lifecycle,
  className,
  children,
}: {
  lifecycle: string;
  className?: string;
  children?: ReactNode;
}) {
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1.5 whitespace-nowrap text-[12px] font-medium text-muted before:h-1.5 before:w-1.5 before:shrink-0 before:rounded-full before:bg-current",
        stateColor[lifecycle],
        className,
      )}
    >
      {children ?? lifecycle}
    </span>
  );
}
