import { ArrowCounterClockwise, Check, CircleNotch } from "@phosphor-icons/react";

import { Button } from "@/components/ui/button";

export function UnsavedBar({
  label,
  hint,
  isMac,
  pending,
  pendingLabel = "Saving…",
  onDiscard,
  onSave,
}: {
  label: string;
  hint?: string;
  isMac: boolean;
  pending: boolean;
  pendingLabel?: string;
  onDiscard: () => void;
  onSave: () => void;
}) {
  return (
    <div data-unsaved-bar className="fixed inset-x-0 bottom-4 z-30 mx-auto max-w-3xl px-4">
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-card border border-border-strong bg-surface px-4 py-2.5 shadow-pop">
        <div className="flex items-center gap-2 text-[13px]">
          <span className="size-2 shrink-0 rounded-full bg-amber" aria-hidden="true" />
          <span className="font-medium text-fg">{label}</span>
          {hint ? <span className="hidden text-[12px] text-muted sm:inline">· {hint}</span> : null}
        </div>

        <div className="flex items-center gap-2">
          <Button type="button" variant="ghost" size="sm" disabled={pending} onClick={onDiscard}>
            <ArrowCounterClockwise aria-hidden="true" />
            Discard
          </Button>
          <Button type="button" variant="primary" size="sm" disabled={pending} onClick={onSave}>
            {pending ? (
              <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
            ) : (
              <Check aria-hidden="true" />
            )}
            {pending ? pendingLabel : "Save changes"}
            <kbd className="ml-1 hidden rounded-code border border-current/25 px-1 font-mono text-[11px] sm:inline">
              {isMac ? "⌘S" : "Ctrl S"}
            </kbd>
          </Button>
        </div>
      </div>
    </div>
  );
}
