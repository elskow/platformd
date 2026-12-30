import type { ReactNode } from "react";

import { Badge } from "@/components/ui/badge";

export function SectionHeader({
  title,
  count,
  aside,
}: {
  title: string;
  count?: number;
  aside?: ReactNode;
}) {
  return (
    <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
      <div className="flex items-center gap-2">
        <h2 className="m-0 text-[14px] font-semibold tracking-[-0.015em] text-fg">{title}</h2>
        {typeof count === "number" ? (
          <Badge variant="neutral" className="font-mono tabular-nums">
            {count}
          </Badge>
        ) : null}
      </div>
      {aside ? <div className="min-w-0">{aside}</div> : null}
    </div>
  );
}
