import { Check, CircleNotch, ArrowCounterClockwise } from "@phosphor-icons/react";

import { Button } from "@/components/ui/button";

export function UnsavedBar({
  count,
  isMac,
  resolving,
  pending,
  onDiscard,
  onSave,
}: {
  count: number;
  isMac: boolean;
  resolving: boolean;
  pending: boolean;
  onDiscard: () => void;
  onSave: () => void;
}) {
  return (
    <div data-unsaved-bar className="fixed inset-x-0 bottom-4 z-30 mx-auto max-w-3xl px-4">
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-card border border-border-strong bg-surface px-4 py-2.5 shadow-pop">
        <div className="flex items-center gap-2 text-[12.5px]">
          <span className="size-2 rounded-full bg-amber" />
          <span className="font-medium text-fg">
            Unsaved changes in {count} {count === 1 ? "section" : "sections"}
          </span>
          <span className="hidden text-muted sm:inline">· Validates &amp; reconciles on save</span>
        </div>

        <div className="flex items-center gap-2">
          <Button type="button" variant="ghost" size="sm" disabled={resolving || pending} onClick={onDiscard}>
            <ArrowCounterClockwise aria-hidden="true" />
            Discard
          </Button>
          <Button type="button" variant="primary" size="sm" disabled={resolving || pending} onClick={onSave}>
            {resolving || pending ? (
              <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
            ) : (
              <Check aria-hidden="true" weight="bold" />
            )}
            {resolving ? "Resolving digest…" : pending ? "Saving…" : "Save changes"}
            <kbd className="ml-1 hidden rounded-code border border-current/25 px-1 font-mono text-[10px] sm:inline">
              {isMac ? "⌘S" : "Ctrl S"}
            </kbd>
          </Button>
        </div>
      </div>
    </div>
  );
}
