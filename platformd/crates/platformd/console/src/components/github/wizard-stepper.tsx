import { Check, Lock } from "lucide-react";

import { WIZARD_STEPS, type WizardStep } from "./types";

export function GithubWizardStepper({
  step,
  completed,
  unlocked,
  onSelect,
}: {
  step: WizardStep;
  completed: (id: WizardStep) => boolean;
  unlocked: (id: WizardStep) => boolean;
  onSelect: (id: WizardStep) => void;
}) {
  return (
    <nav
      aria-label="GitHub setup progress"
      className="mb-4 grid grid-cols-1 divide-y divide-border overflow-hidden rounded-lg border border-border bg-surface sm:grid-cols-4 sm:divide-x sm:divide-y-0"
    >
      {WIZARD_STEPS.map((item) => {
        const active = step === item.id;
        const done = completed(item.id);
        const available = unlocked(item.id);

        return (
          <button
            key={item.id}
            type="button"
            disabled={!available}
            aria-current={active ? "step" : undefined}
            onClick={() => onSelect(item.id)}
            className={`relative flex items-center gap-3 px-4 py-3 text-left transition-colors ${
              active
                ? "bg-surface-2/85 text-fg"
                : available
                  ? "bg-surface text-fg-2 hover:bg-surface-2/40"
                  : "cursor-not-allowed bg-surface-2/30 text-muted"
            }`}
          >
            {active ? <span aria-hidden="true" className="absolute inset-x-0 bottom-0 h-0.5 bg-fg" /> : null}

            <span
              className={`grid size-6 shrink-0 place-items-center rounded-full font-mono text-[11px] font-semibold ${
                active
                  ? "bg-fg text-bg"
                  : done
                    ? "border border-green/40 bg-green-soft text-green"
                    : available
                      ? "border border-border-strong bg-surface-2 text-fg-2"
                      : "border border-border bg-surface text-muted"
              }`}
            >
              {done && !active ? (
                <Check aria-hidden="true" className="size-3.5" />
              ) : !available ? (
                <Lock aria-hidden="true" className="size-3" />
              ) : (
                item.id
              )}
            </span>

            <span className="min-w-0 flex-1">
              <span
                className={`block truncate text-[12.5px] leading-tight ${
                  active ? "font-semibold text-fg" : available ? "font-medium text-fg-2" : "font-medium text-muted"
                }`}
              >
                {item.title}
              </span>
              <span className="mt-0.5 block truncate text-[11px] text-muted">{item.subtitle}</span>
            </span>
          </button>
        );
      })}
    </nav>
  );
}
