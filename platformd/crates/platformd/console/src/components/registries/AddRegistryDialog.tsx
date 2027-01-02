import { useState } from "react";
import { CircleNotch } from "@phosphor-icons/react";

import { useAddRegistry } from "../../api/hooks";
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
import { Checkbox } from "../ui/checkbox";
import { Input } from "../ui/input";
import { Label } from "../ui/label";
import { useToast } from "../ui/toast";
import { errorMessage } from "@/lib/errors";

const COMMON_HOSTS = ["ghcr.io", "docker.io", "registry.gitlab.com", "gcr.io"] as const;

export function AddRegistryDialog({
  open,
  onOpenChange,
  onSaved,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onSaved: (host: string) => void;
}) {
  const change = useAddRegistry();
  const toast = useToast();
  const [host, setHost] = useState("");
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [verify, setVerify] = useState(true);

  const ready = host.trim().length > 0 && username.trim().length > 0 && password.length > 0;

  const resetForm = () => {
    setHost("");
    setUsername("");
    setPassword("");
    setVerify(true);
    change.reset();
  };

  return (
    <AlertDialog
      open={open}
      onOpenChange={(next) => {
        if (change.isPending) return;
        if (!next) resetForm();
        onOpenChange(next);
      }}
    >
      <AlertDialogContent className="w-[min(460px,calc(100%-2rem))]">
        <AlertDialogHeader>
          <AlertDialogTitle>Add registry</AlertDialogTitle>
          <AlertDialogDescription>
            Credentials are stored locally on this node for image pulls and are never shown again.
          </AlertDialogDescription>
        </AlertDialogHeader>

        <form
          noValidate
          className="mt-4 flex flex-col gap-3.5"
          onSubmit={(event) => {
            event.preventDefault();
            if (!ready || change.isPending) return;
            const trimmedHost = host.trim();
            change.mutate(
              { host: trimmedHost, username: username.trim(), password, verify },
              {
                onSuccess: () => {
                  resetForm();
                  onOpenChange(false);
                  onSaved(trimmedHost);
                },
                onError: (error) =>
                  toast.error(errorMessage(error, "Could not save registry credentials.")),
              },
            );
          }}
        >
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="reg-host">Host</Label>
            <Input
              id="reg-host"
              placeholder="ghcr.io"
              autoComplete="off"
              spellCheck={false}
              autoCapitalize="none"
              autoCorrect="off"
              autoFocus
              value={host}
              onChange={(event) => setHost(event.target.value)}
              className="font-mono"
            />
            <div className="flex flex-wrap items-center gap-x-2.5 gap-y-1 pt-0.5">
              {COMMON_HOSTS.map((preset) => {
                const active = host.trim() === preset;
                return (
                  <button
                    key={preset}
                    type="button"
                    onClick={() => setHost(preset)}
                    className={`cursor-pointer bg-transparent p-0 font-mono text-[12px] transition-colors ${
                      active
                        ? "font-semibold text-fg underline underline-offset-4"
                        : "text-muted hover:text-fg"
                    }`}
                  >
                    {preset}
                  </button>
                );
              })}
            </div>
          </div>

          <div className="flex flex-col gap-1.5">
            <Label htmlFor="reg-user">Username</Label>
            <Input
              id="reg-user"
              placeholder="robot$deploy"
              autoComplete="off"
              spellCheck={false}
              autoCapitalize="none"
              autoCorrect="off"
              value={username}
              onChange={(event) => setUsername(event.target.value)}
            />
          </div>

          <div className="flex flex-col gap-1.5">
            <Label htmlFor="reg-password">Password or token</Label>
            <Input
              id="reg-password"
              type="password"
              placeholder="ghp_••••••••"
              autoComplete="new-password"
              value={password}
              onChange={(event) => setPassword(event.target.value)}
            />
          </div>

          <label
            htmlFor="reg-verify"
            className="flex cursor-pointer select-none items-center gap-2 pt-0.5 text-[13px] text-fg-2"
          >
            <Checkbox
              id="reg-verify"
              checked={verify}
              onCheckedChange={(checked) => setVerify(checked === true)}
            />
            <span>Verify credentials before saving</span>
          </label>

          <AlertDialogFooter className="mt-2">
            <AlertDialogCancel disabled={change.isPending}>Cancel</AlertDialogCancel>
            <Button type="submit" variant="primary" size="sm" disabled={!ready || change.isPending}>
              {change.isPending ? (
                <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
              ) : null}
              {change.isPending ? "Saving…" : "Save credentials"}
            </Button>
          </AlertDialogFooter>
        </form>
      </AlertDialogContent>
    </AlertDialog>
  );
}
