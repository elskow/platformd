import { useState } from "react";
import { CircleNotch, Trash } from "@phosphor-icons/react";

import { ApiError } from "@/api/client";
import { useDeleteApp } from "@/api/hooks";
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

export function DeleteAppDialog({
  name,
  onClose,
  onDeleted,
}: {
  name: string;
  onClose: () => void;
  onDeleted: () => void;
}) {
  const remove = useDeleteApp();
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
        setError(reason instanceof ApiError ? reason.message : "The delete failed.");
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
          <AlertDialogTitle>Delete {name}?</AlertDialogTitle>
          <AlertDialogDescription>
            This stops {name}, removes its units and routes, and updates apps.yaml. Secrets stay on disk.
          </AlertDialogDescription>
        </AlertDialogHeader>
        <Field wide className="mt-3">
          <Label htmlFor="delete-confirm">
            Type <code className="font-mono">{name}</code> to confirm
          </Label>
          <Input
            id="delete-confirm"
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
            {busy ? "Deleting…" : "Delete app"}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
