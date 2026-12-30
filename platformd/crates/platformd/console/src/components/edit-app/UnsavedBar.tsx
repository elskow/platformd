import { UnsavedBar as SharedUnsavedBar } from "@/components/unsaved-bar";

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
    <SharedUnsavedBar
      label={`Unsaved changes in ${count} ${count === 1 ? "section" : "sections"}`}
      hint="Validates & reconciles on save"
      isMac={isMac}
      pending={resolving || pending}
      pendingLabel={resolving ? "Resolving digest…" : "Saving…"}
      onDiscard={onDiscard}
      onSave={onSave}
    />
  );
}
