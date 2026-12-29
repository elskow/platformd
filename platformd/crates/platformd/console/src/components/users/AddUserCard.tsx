import { useState } from "react";
import { CircleNotch, UserPlus, X } from "@phosphor-icons/react";

import { useCreateUser } from "../../api/hooks";
import { Button } from "../ui/button";
import { Input } from "../ui/input";
import { Label } from "../ui/label";
import { useToast } from "../ui/toast";
import { errorMessage } from "@/lib/errors";

export function AddUserCard({ onCreated, onCancel }: { onCreated: (username: string) => void; onCancel: () => void }) {
  const create = useCreateUser();
  const toast = useToast();
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const ready = username.trim().length > 0 && password.length > 0;

  return (
    <form
      className="overflow-hidden rounded-card border border-border bg-surface"
      onSubmit={(event) => {
        event.preventDefault();
        if (!ready) return;
        const nextName = username.trim();
        create.mutate(
          { username: nextName, password },
          {
            onSuccess: () => {
              setUsername("");
              setPassword("");
              onCreated(nextName);
            },
            onError: (error) => toast.error(errorMessage(error, "Could not create the user.")),
          },
        );
      }}
    >
      <div className="flex items-center justify-between gap-2 border-b border-border bg-surface-2/40 px-4 py-2.5">
        <div className="flex items-center gap-2">
          <UserPlus className="size-3.5 text-faint" aria-hidden="true" />
          <h2 className="m-0 text-[13px] font-medium text-fg">Add user</h2>
          <span className="inline-flex h-4.5 items-center rounded-full border border-border bg-bg px-2 font-mono text-[11px] text-muted">
            viewer
          </span>
        </div>
        <Button
          type="button"
          variant="ghost"
          size="icon"
          className="size-6 text-muted hover:text-fg"
          aria-label="Close add user form"
          onClick={onCancel}
        >
          <X className="size-3.5" aria-hidden="true" />
        </Button>
      </div>

      <div className="grid grid-cols-2 gap-4 p-4 [@media(max-width:820px)]:grid-cols-1">
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="new-username" className="text-[12px] font-medium text-fg-2">
            Username
          </Label>
          <Input
            id="new-username"
            autoComplete="off"
            autoFocus
            placeholder="alice"
            value={username}
            onChange={(event) => setUsername(event.target.value)}
            className="h-8 bg-bg text-[12.5px]"
          />
          <p className="m-0 text-[12px] text-muted">3–32 chars (a–z, 0–9, ., -, _)</p>
        </div>

        <div className="flex flex-col gap-1.5">
          <Label htmlFor="new-password" className="text-[12px] font-medium text-fg-2">
            Initial password
          </Label>
          <Input
            id="new-password"
            type="password"
            autoComplete="new-password"
            placeholder="Temporary password"
            value={password}
            onChange={(event) => setPassword(event.target.value)}
            className="h-8 bg-bg text-[12.5px]"
          />
          <p className="m-0 text-[12px] text-muted">At least 10 characters.</p>
        </div>
      </div>

      <div className="flex flex-wrap items-center justify-between gap-3 border-t border-border bg-surface-2/30 px-4 py-2.5">
        <p className="m-0 text-[12px] text-muted">
          New accounts start as <span className="font-mono text-fg-2">viewer</span> and can be promoted below.
        </p>
        <div className="flex items-center gap-2">
          <Button type="button" variant="ghost" size="sm" className="h-8 text-[12px]" onClick={onCancel}>
            Cancel
          </Button>
          <Button
            type="submit"
            variant="primary"
            size="sm"
            className="h-8 gap-1.5"
            disabled={!ready || create.isPending}
          >
            {create.isPending ? (
              <CircleNotch className="size-3.5 motion-safe:animate-spin" aria-hidden="true" />
            ) : (
              <UserPlus className="size-3.5" aria-hidden="true" />
            )}
            Create user
          </Button>
        </div>
      </div>
    </form>
  );
}
