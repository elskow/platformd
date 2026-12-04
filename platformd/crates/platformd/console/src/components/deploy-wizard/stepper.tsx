import { Fragment } from "react";
import { Check, ChevronRight } from "lucide-react";

const STEPS = [
  { id: 1 as const, label: "Name" },
  { id: 2 as const, label: "Apps" },
  { id: 3 as const, label: "Review" },
];

export function Stepper({
  step,
  deployment,
  canGoStep2,
  canGoStep3,
  onSelect,
}: {
  step: 1 | 2 | 3;
  deployment: string;
  canGoStep2: boolean;
  canGoStep3: boolean;
  onSelect: (next: 1 | 2 | 3) => void;
}) {
  return (
    <nav
      aria-label="Deployment steps"
      className="flex flex-wrap items-center justify-between gap-2 border-b border-border pb-3"
    >
      <ol className="m-0 flex list-none flex-wrap items-center gap-2 p-0">
        {STEPS.map((item, index) => {
          const isCurrent = step === item.id;
          const isDone = step > item.id;
          const canNavigate = item.id === 1 || (item.id === 2 && canGoStep2) || (item.id === 3 && canGoStep3);

          return (
            <Fragment key={item.id}>
              {index > 0 ? (
                <li aria-hidden="true" className="text-faint/70">
                  <ChevronRight className="size-3.5" />
                </li>
              ) : null}
              <li>
                <button
                  type="button"
                  disabled={!canNavigate || isCurrent}
                  aria-current={isCurrent ? "step" : undefined}
                  onClick={() => onSelect(item.id)}
                  className={`inline-flex items-center gap-2 rounded-control px-1.5 py-1 text-[12.5px] transition-colors duration-120 ease-quiet ${
                    isCurrent
                      ? "font-medium text-fg"
                      : canNavigate
                        ? "cursor-pointer text-muted hover:text-fg"
                        : "cursor-default text-faint"
                  }`}
                >
                  <span
                    className={`grid size-5 shrink-0 place-items-center rounded-full border font-mono text-[10.5px] font-medium ${
                      isCurrent
                        ? "border-fg bg-fg text-bg"
                        : isDone
                          ? "border-border bg-surface-2 text-fg"
                          : "border-border bg-bg text-faint"
                    }`}
                  >
                    {isDone ? <Check className="size-3" aria-hidden="true" /> : item.id}
                  </span>
                  <span>{item.label}</span>
                </button>
              </li>
            </Fragment>
          );
        })}
      </ol>

      <span className="font-mono text-[11px] text-faint">
        {deployment && step > 1 ? deployment : `Step ${step} of 3`}
      </span>
    </nav>
  );
}
