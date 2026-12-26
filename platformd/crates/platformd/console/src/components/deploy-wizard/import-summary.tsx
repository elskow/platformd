import { useState } from "react";
import { AlertTriangle, CheckCircle2, ChevronDown, X } from "lucide-react";

import type { ImportNotice } from "@/api/client";

export function ImportSummary({
  count,
  warnings,
  onDismiss,
}: {
  count: number;
  warnings: ImportNotice[];
  onDismiss: () => void;
}) {
  const [expanded, setExpanded] = useState(warnings.length > 0);

  return (
    <div className="border-b border-border bg-surface-2/35 px-4 py-2.5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2 text-[12px] text-fg-2">
          <CheckCircle2 className="size-3.5 shrink-0 text-green" aria-hidden="true" />
          <span>
            Imported <strong>{count}</strong> {count === 1 ? "service" : "services"} from Docker Compose
          </span>
          {warnings.length > 0 ? (
            <button
              type="button"
              onClick={() => setExpanded((open) => !open)}
              className="inline-flex cursor-pointer items-center gap-1 rounded-full border border-amber-500/35 bg-amber-500/10 px-2 py-0.5 text-[11px] font-medium text-amber-700 dark:text-amber-300"
            >
              <AlertTriangle className="size-3" aria-hidden="true" />
              {warnings.length} {warnings.length === 1 ? "note" : "notes"}
              <ChevronDown
                className={`size-3 transition-transform ${expanded ? "rotate-180" : ""}`}
                aria-hidden="true"
              />
            </button>
          ) : null}
        </div>
        <button
          type="button"
          onClick={onDismiss}
          aria-label="Dismiss import summary"
          className="grid size-6 cursor-pointer place-items-center rounded text-faint hover:bg-surface-2 hover:text-fg"
        >
          <X className="size-3.5" aria-hidden="true" />
        </button>
      </div>

      {expanded && warnings.length > 0 ? (
        <ul className="m-0 mt-2 flex list-none flex-col gap-1 border-t border-border/60 pt-2 pl-0 text-[11.5px] text-muted">
          {warnings.map((w, idx) => (
            <li key={idx} className="leading-relaxed">
              {w.service ? <span className="font-mono text-fg-2">{w.service}: </span> : null}
              {w.message}
            </li>
          ))}
        </ul>
      ) : null}
    </div>
  );
}
