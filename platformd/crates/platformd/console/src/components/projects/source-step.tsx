import type { ReactNode } from "react";
import { Check, Lock } from "lucide-react";

interface StepProps {
  index: number;
  title: string;
  description?: string;
  disabled?: boolean;
  completed?: boolean;
  headerAction?: ReactNode;
  children: ReactNode;
}

export function Step({
  index,
  title,
  description,
  disabled = false,
  completed = false,
  headerAction,
  children,
}: StepProps) {
  return (
    <section aria-disabled={disabled || undefined} className="rounded-lg border border-border bg-surface shadow-2xs">
      <div
        className={`flex flex-wrap items-center justify-between gap-2 rounded-t-lg border-b border-border px-4 py-3 ${
          disabled ? "bg-surface-2/25" : "bg-surface-2/40"
        }`}
      >
        <div className="flex min-w-0 items-center gap-2.5">
          <span
            className={`grid size-6 shrink-0 place-items-center rounded-full font-mono text-[11px] font-semibold ${
              completed
                ? "border border-green/40 bg-green-soft text-green"
                : disabled
                  ? "border border-border bg-surface text-muted"
                  : "bg-fg text-bg"
            }`}
          >
            {completed ? <Check aria-hidden="true" className="size-3.5" /> : index}
          </span>

          <div className="min-w-0">
            <h2 className={`m-0 text-[13px] font-semibold leading-snug ${disabled ? "text-muted" : "text-fg"}`}>
              {title}
            </h2>
            {description ? <p className="m-0 mt-0.5 text-[12px] leading-snug text-muted">{description}</p> : null}
          </div>
        </div>

        <div className="flex shrink-0 items-center gap-2">
          {headerAction}
          {disabled ? (
            <span className="inline-flex h-5 items-center gap-1 rounded-full border border-border bg-surface px-2 text-[11px] text-muted">
              <Lock aria-hidden="true" className="size-2.5" />
              Complete previous step
            </span>
          ) : completed ? (
            <span className="inline-flex h-5 items-center gap-1.5 rounded-full border border-green/35 bg-green-soft px-2 text-[11px] font-medium text-fg">
              <span className="size-1.5 rounded-full bg-green" />
              Ready
            </span>
          ) : null}
        </div>
      </div>

      <div className={disabled ? "pointer-events-none select-none rounded-b-lg bg-surface-2/15 p-4" : "p-4"}>
        {children}
      </div>
    </section>
  );
}
