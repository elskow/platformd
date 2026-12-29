import { useState } from "react";
import { CircleNotch, Trash } from "@phosphor-icons/react";

import { ApiError } from "@/api/client";
import { useDeleteDeployment } from "@/api/hooks";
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

export function RemoveDeploymentDialog({
  name,
  apps,
  onClose,
  onDeleted,
}: {
  name: string;
  apps: number;
  onClose: () => void;
  onDeleted: () => void;
}) {
  const remove = useDeleteDeployment();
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
        setError(reason instanceof ApiError ? reason.message : "Could not remove the deployment.");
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
          <AlertDialogTitle>Remove deployment {name}?</AlertDialogTitle>
          <AlertDialogDescription>
            This deletes {apps === 1 ? "its single app" : `all ${apps} apps`} and updates apps.yaml. Their
            units stop on the next reconcile; secrets stay on disk.
          </AlertDialogDescription>
        </AlertDialogHeader>
        <Field wide className="mt-3">
          <Label htmlFor="remove-deployment-confirm">
            Type <code className="font-mono">{name}</code> to confirm
          </Label>
          <Input
            id="remove-deployment-confirm"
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
            {busy ? "Removing…" : "Remove deployment"}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
