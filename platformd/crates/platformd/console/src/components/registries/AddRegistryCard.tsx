import { useState } from "react";
import { Check, Container, LoaderCircle, Lock, X } from "lucide-react";

import { useRegistryChange } from "../../api/hooks";
import { ApiError } from "../../api/client";
import { Button } from "../ui/button";
import { Checkbox } from "../ui/checkbox";
import { Input } from "../ui/input";
import { Label } from "../ui/label";

const COMMON_HOSTS = ["ghcr.io", "docker.io", "registry.gitlab.com", "gcr.io"] as const;

export function AddRegistryCard({ onSaved, onCancel }: { onSaved: (host: string) => void; onCancel: () => void }) {
  const change = useRegistryChange();
  const [host, setHost] = useState("");
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [verify, setVerify] = useState(true);

  const failure = change.error instanceof ApiError ? change.error.message : null;
  const ready = host.trim().length > 0 && username.trim().length > 0 && password.length > 0;

  return (
    <form
      className="overflow-hidden rounded-lg border border-border bg-bg"
      onSubmit={(event) => {
        event.preventDefault();
        if (!ready) return;
        const trimmedHost = host.trim();
        change.mutate(
          { host: trimmedHost, username: username.trim(), password, verify },
          {
            onSuccess: () => {
              setHost("");
              setUsername("");
              setPassword("");
              onSaved(trimmedHost);
            },
          },
        );
      }}
    >
      <div className="flex items-center justify-between gap-2 border-b border-border bg-surface-2/40 px-4 py-2.5">
        <div className="flex items-center gap-2">
          <Container className="size-3.5 text-faint" aria-hidden="true" />
          <h2 className="m-0 text-[13px] font-medium text-fg">Add registry</h2>
          <span className="inline-flex h-4.5 items-center rounded-full border border-border bg-bg px-2 font-mono text-[10.5px] text-muted">
            write-only
          </span>
        </div>
        <Button
          type="button"
          variant="ghost"
          size="icon"
          className="size-6 text-muted hover:text-fg"
          aria-label="Close add registry form"
          onClick={onCancel}
        >
          <X className="size-3.5" aria-hidden="true" />
        </Button>
      </div>

      <div className="flex flex-col gap-4 p-4">
        <div className="grid grid-cols-3 gap-4 [@media(max-width:820px)]:grid-cols-1">
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="reg-host" className="text-[12px] font-medium text-fg-2">
              Host
            </Label>
            <Input
              id="reg-host"
              placeholder="ghcr.io"
              autoComplete="off"
              autoFocus
              value={host}
              onChange={(event) => setHost(event.target.value)}
              className="h-8 bg-bg font-mono text-[12.5px]"
            />
          </div>

          <div className="flex flex-col gap-1.5">
            <Label htmlFor="reg-user" className="text-[12px] font-medium text-fg-2">
              Username
            </Label>
            <Input
              id="reg-user"
              placeholder="robot$deploy"
              autoComplete="off"
              value={username}
              onChange={(event) => setUsername(event.target.value)}
              className="h-8 bg-bg text-[12.5px]"
            />
          </div>

          <div className="flex flex-col gap-1.5">
            <Label htmlFor="reg-password" className="text-[12px] font-medium text-fg-2">
              Password or token
            </Label>
            <Input
              id="reg-password"
              type="password"
              placeholder="ghp_••••••••"
              autoComplete="new-password"
              value={password}
              onChange={(event) => setPassword(event.target.value)}
              className="h-8 bg-bg text-[12.5px]"
            />
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          <span className="text-[11px] text-faint">Presets:</span>
          {COMMON_HOSTS.map((preset) => (
            <button
              key={preset}
              type="button"
              onClick={() => setHost(preset)}
              className={`rounded-control border px-1.5 py-px font-mono text-[11px] transition-colors duration-120 ease-quiet ${
                host.trim() === preset
                  ? "border-fg-2/40 bg-surface-2 text-fg"
                  : "border-border bg-bg text-muted hover:bg-surface-2/60 hover:text-fg"
              }`}
            >
              {preset}
            </button>
          ))}
        </div>
      </div>

      <div className="flex flex-wrap items-center justify-between gap-3 border-t border-border bg-surface-2/30 px-4 py-2.5">
        <label
          htmlFor="reg-verify"
          className="flex cursor-pointer items-center gap-2 text-[12px] text-fg-2 select-none"
        >
          <Checkbox id="reg-verify" checked={verify} onCheckedChange={(checked) => setVerify(checked === true)} />
          <span>Verify credentials before saving</span>
        </label>

        <div className="flex items-center gap-2">
          <Button type="button" variant="ghost" size="sm" className="h-8 text-[12px]" onClick={onCancel}>
            Cancel
          </Button>
          <Button
            type="submit"
            variant="primary"
            size="sm"
            className="h-8 gap-1.5"
            disabled={!ready || change.isPending}
          >
            {change.isPending ? (
              <LoaderCircle aria-hidden="true" className="size-3.5 motion-safe:animate-spin" />
            ) : (
              <Check aria-hidden="true" className="size-3.5" />
            )}
            Save credentials
          </Button>
        </div>
      </div>

      <div className="flex items-center gap-2 border-t border-border/60 bg-bg px-4 py-2 text-[11.5px] text-muted">
        <Lock className="size-3 shrink-0 text-faint" aria-hidden="true" />
        <span>Stored on this node only for image pulls. Credentials are never shown again after saving.</span>
      </div>

      {failure ? (
        <p className="m-0 border-t border-border bg-surface-2/60 px-4 py-2 text-[12px] text-red" role="alert">
          {failure}
        </p>
      ) : null}
    </form>
  );
}
