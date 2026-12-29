import { Check, Lock } from "@phosphor-icons/react";

import { cn } from "@/lib/utils";

export type StepperItem<T extends number> = {
  id: T;
  label: string;
  subtitle?: string;
  completed?: boolean;
  unlocked?: boolean;
};

export function WizardStepperBar<T extends number>({
  ariaLabel,
  steps,
  current,
  onSelect,
  className,
}: {
  ariaLabel: string;
  steps: readonly StepperItem<T>[];
  current: T;
  onSelect: (id: T) => void;
  className?: string;
}) {
  const colsClass =
    steps.length === 4 ? "sm:grid-cols-4" : steps.length === 2 ? "sm:grid-cols-2" : "sm:grid-cols-3";

  return (
    <nav
      aria-label={ariaLabel}
      className={cn(
        "grid grid-cols-1 divide-y divide-border overflow-hidden rounded-card border border-border bg-surface sm:divide-x sm:divide-y-0",
        colsClass,
        className,
      )}
    >
      {steps.map((item) => {
        const active = item.id === current;
        const done = Boolean(item.completed);
        const unlocked = item.unlocked ?? true;
        const clickable = unlocked && !active;

        return (
          <button
            key={item.id}
            type="button"
            disabled={!unlocked}
            aria-current={active ? "step" : undefined}
            onClick={() => {
              if (clickable) onSelect(item.id);
            }}
            className={cn(
              "relative flex items-center gap-3 px-4 py-3 text-left transition-colors duration-150 ease-quiet",
              active
                ? "bg-surface-2/80 text-fg"
                : unlocked
                  ? "cursor-pointer bg-surface text-fg-2 hover:bg-surface-2/50"
                  : "cursor-not-allowed bg-surface-2/30 text-muted",
            )}
          >
            {active ? (
              <span aria-hidden="true" className="absolute inset-x-0 bottom-0 h-0.5 bg-fg" />
            ) : null}

            <span
              className={cn(
                "grid size-6 shrink-0 place-items-center rounded-full border font-mono text-[11px] font-semibold",
                active
                  ? "border-accent bg-accent text-accent-fg"
                  : done
                    ? "border-green-border bg-green-soft text-green"
                    : unlocked
                      ? "border-border-strong bg-surface-2 text-fg-2"
                      : "border-border bg-surface text-faint",
              )}
            >
              {done && !active ? (
                <Check aria-hidden="true" className="size-3" weight="bold" />
              ) : !unlocked ? (
                <Lock aria-hidden="true" className="size-3" />
              ) : (
                item.id
              )}
            </span>

            <span className="min-w-0 flex-1">
              <span
                className={cn(
                  "block truncate text-[12.5px] leading-tight",
                  active ? "font-semibold text-fg" : unlocked ? "font-medium text-fg-2" : "font-medium text-muted",
                )}
              >
                {item.label}
              </span>
              {item.subtitle ? (
                <span className="mt-0.5 block truncate text-[11px] text-muted">{item.subtitle}</span>
              ) : null}
            </span>
          </button>
        );
      })}
    </nav>
  );
}
