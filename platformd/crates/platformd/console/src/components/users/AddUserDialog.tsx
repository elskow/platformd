import { useState } from "react";
import { CircleNotch } from "@phosphor-icons/react";

import { useCreateUser } from "../../api/hooks";
import {
  AlertDialog,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "../ui/alert-dialog";
import { Button } from "../ui/button";
import { Input } from "../ui/input";
import { Label } from "../ui/label";
import { useToast } from "../ui/toast";
import { errorMessage } from "@/lib/errors";

export function AddUserDialog({
  open,
  onOpenChange,
  onCreated,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onCreated: (username: string) => void;
}) {
  const create = useCreateUser();
  const toast = useToast();
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const ready = username.trim().length > 0 && password.length > 0;

  const resetForm = () => {
    setUsername("");
    setPassword("");
    create.reset();
  };

  return (
    <AlertDialog
      open={open}
      onOpenChange={(next) => {
        if (create.isPending) return;
        if (!next) resetForm();
        onOpenChange(next);
      }}
    >
      <AlertDialogContent className="w-[min(440px,calc(100%-2rem))]">
        <AlertDialogHeader>
          <AlertDialogTitle>Add user</AlertDialogTitle>
          <AlertDialogDescription>
            New accounts start as viewer and can be promoted from the accounts list.
          </AlertDialogDescription>
        </AlertDialogHeader>

        <form
          noValidate
          className="mt-4 flex flex-col gap-3.5"
          onSubmit={(event) => {
            event.preventDefault();
            if (!ready || create.isPending) return;
            const nextName = username.trim();
            create.mutate(
              { username: nextName, password },
              {
                onSuccess: () => {
                  resetForm();
                  onOpenChange(false);
                  onCreated(nextName);
                },
                onError: (error) => toast.error(errorMessage(error, "Could not create the user.")),
              },
            );
          }}
        >
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="new-username">Username</Label>
            <Input
              id="new-username"
              autoComplete="off"
              spellCheck={false}
              autoCapitalize="none"
              autoCorrect="off"
              autoFocus
              placeholder="alice"
              value={username}
              onChange={(event) => setUsername(event.target.value)}
            />
            <p className="m-0 text-[12px] text-faint">3–32 chars (a–z, 0–9, ., -, _)</p>
          </div>

          <div className="flex flex-col gap-1.5">
            <Label htmlFor="new-password">Initial password</Label>
            <Input
              id="new-password"
              type="password"
              autoComplete="new-password"
              placeholder="At least 10 characters"
              value={password}
              onChange={(event) => setPassword(event.target.value)}
            />
          </div>

          <AlertDialogFooter className="mt-2">
            <AlertDialogCancel disabled={create.isPending}>Cancel</AlertDialogCancel>
            <Button type="submit" variant="primary" size="sm" disabled={!ready || create.isPending}>
              {create.isPending ? (
                <CircleNotch className="motion-safe:animate-spin" aria-hidden="true" />
              ) : null}
              {create.isPending ? "Creating…" : "Create user"}
            </Button>
          </AlertDialogFooter>
        </form>
      </AlertDialogContent>
    </AlertDialog>
  );
}
