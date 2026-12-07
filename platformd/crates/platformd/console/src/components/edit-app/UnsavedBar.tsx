import { Check, LoaderCircle, RotateCcw } from "lucide-react";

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
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-border bg-surface/95 px-4 py-2.5 shadow-lg backdrop-blur-xs">
        <div className="flex items-center gap-2 text-[12.5px]">
          <span className="size-2 rounded-full bg-amber-500" />
          <span className="font-medium text-fg">
            Unsaved changes in {count} {count === 1 ? "section" : "sections"}
          </span>
          <span className="hidden text-muted sm:inline">· Validates &amp; reconciles on save</span>
        </div>

        <div className="flex items-center gap-2">
          <Button type="button" variant="ghost" size="sm" disabled={resolving || pending} onClick={onDiscard}>
            <RotateCcw aria-hidden="true" />
            Discard
          </Button>
          <Button type="button" variant="primary" size="sm" disabled={resolving || pending} onClick={onSave}>
            {resolving || pending ? (
              <LoaderCircle aria-hidden="true" className="motion-safe:animate-spin" />
            ) : (
              <Check aria-hidden="true" />
            )}
            {resolving ? "Resolving digest…" : pending ? "Saving…" : "Save changes"}
            <kbd className="ml-1 hidden rounded border border-white/20 bg-white/10 px-1 font-mono text-[10px] sm:inline">
              {isMac ? "⌘ + S" : "Ctrl+S"}
            </kbd>
          </Button>
        </div>
      </div>
    </div>
  );
}
