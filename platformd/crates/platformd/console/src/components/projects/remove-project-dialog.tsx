import { useState } from "react";
import { CircleNotch, Trash } from "@phosphor-icons/react";

import { ApiError } from "@/api/client";
import { useDeleteProject } from "@/api/project-hooks";
import { Field, FieldError } from "@/components/field";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";

export function RemoveProjectDialog({
  name,
  onClose,
  onDeleted,
}: {
  name: string;
  onClose: () => void;
  onDeleted: () => void;
}) {
  const remove = useDeleteProject();
  const [typed, setTyped] = useState("");
  const [error, setError] = useState<string | null>(null);
  const busy = remove.isPending;
  const matches = typed === name;

  const confirm = (event: { preventDefault: () => void }) => {
    event.preventDefault();
    if (!matches || busy) {
      return;
    }
    setError(null);
    remove.mutate(name, {
      onSuccess: onDeleted,
      onError: (reason) => {
        setError(reason instanceof ApiError ? reason.message : "Could not remove the project.");
      },
    });
  };

  return (
    <AlertDialog
      open
      onOpenChange={(open) => {
        if (!open && !busy) onClose();
      }}
    >
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>Remove {name}?</AlertDialogTitle>
          <AlertDialogDescription>
            This removes the project entry, deletes its cached contract, and updates apps.yaml. Its apps stop on the next
            reconcile; secrets stay on disk.
          </AlertDialogDescription>
        </AlertDialogHeader>
        <Field wide className="mt-3">
          <Label htmlFor="remove-project-confirm">
            Type <code className="font-mono">{name}</code> to confirm
          </Label>
          <Input
            id="remove-project-confirm"
            autoFocus
            value={typed}
            onChange={(event) => setTyped(event.target.value)}
            spellCheck={false}
            autoComplete="off"
            className="h-8 bg-bg font-mono text-[12.5px]"
          />
        </Field>
        {error ? <FieldError className="mt-2">{error}</FieldError> : null}
        <AlertDialogFooter>
          <AlertDialogCancel disabled={busy}>Cancel</AlertDialogCancel>
          <AlertDialogAction disabled={!matches || busy} onClick={confirm}>
            {busy ? (
              <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
            ) : (
              <Trash aria-hidden="true" />
            )}
            {busy ? "Removing…" : "Remove project"}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
