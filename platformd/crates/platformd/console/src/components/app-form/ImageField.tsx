import { useRef, useState } from "react";
import { CheckCircle, CircleNotch, Lock } from "@phosphor-icons/react";

import { ApiError } from "@/api/client";
import { useResolveImage } from "@/api/hooks";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { isPinnedImage } from "@/lib/app-rules";

export function ImageField({
  id,
  value,
  error,
  onChange,
}: {
  id: string;
  value: string;
  error?: string;
  onChange: (value: string) => void;
}) {
  const resolve = useResolveImage();
  const [resolveNote, setResolveNote] = useState<string | null>(null);
  const latestValueRef = useRef(value);
  latestValueRef.current = value;
  const pinned = isPinnedImage(value);
  const canPin = value.trim().length > 0 && !pinned;
  const resolveError = resolve.error instanceof ApiError ? resolve.error.message : null;
  const shownError = error || resolveError;

  const pinNow = () => {
    const requested = value;
    setResolveNote(null);
    resolve.mutate(requested, {
      onSuccess: (result) => {
        if (latestValueRef.current !== requested) return;
        onChange(result.pinned);
        setResolveNote("Resolved and pinned sha256 digest.");
      },
    });
  };

  return (
    <div className="col-span-full flex flex-col gap-1.5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <Label htmlFor={id} className="text-[12px] font-medium text-fg-2">
          Image
        </Label>
        {pinned ? (
          <span className="inline-flex items-center gap-1 font-mono text-[11.5px] text-green">
            <Lock className="size-3" aria-hidden="true" />
            sha256 pinned
          </span>
        ) : value.trim() ? (
          <span className="text-[12px] text-muted">Will resolve sha256 automatically on submit</span>
        ) : null}
      </div>

      <div className="flex flex-wrap items-center gap-2">
        <Input
          id={id}
          value={value}
          spellCheck={false}
          autoComplete="off"
          placeholder="ghcr.io/org/app:v1 or repo/app:tag@sha256:..."
          aria-invalid={shownError ? true : undefined}
          onChange={(event) => {
            if (resolve.error) resolve.reset();
            setResolveNote(null);
            onChange(event.target.value);
          }}
          className="h-8 min-w-60 flex-1 bg-bg font-mono text-[12.5px] aria-[invalid=true]:border-red"
        />
        {canPin ? (
          <Button
            type="button"
            variant="default"
            size="sm"
            className="h-8 shrink-0"
            disabled={resolve.isPending}
            onClick={pinNow}
          >
            {resolve.isPending ? (
              <CircleNotch aria-hidden="true" className="size-3.5 motion-safe:animate-spin" />
            ) : (
              <Lock aria-hidden="true" className="size-3.5" />
            )}
            {resolve.isPending ? "Resolving…" : "Pin digest"}
          </Button>
        ) : null}
      </div>

      {shownError ? (
        <p className="m-0 text-[12px] text-red" role="alert">
          {shownError}
        </p>
      ) : resolveNote ? (
        <p className="m-0 flex items-center gap-1.5 text-[12px] text-green">
          <CheckCircle className="size-3.5 shrink-0" aria-hidden="true" />
          <span>{resolveNote}</span>
        </p>
      ) : (
        <p className="m-0 text-[12px] text-muted">
          Enter any tag like <code className="font-mono text-fg-2">nginx:1.27-alpine</code> or a full{" "}
          <code className="font-mono text-fg-2">@sha256:…</code> reference.
        </p>
      )}
    </div>
  );
}
