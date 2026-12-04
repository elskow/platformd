import { useState } from "react";
import { Container, LoaderCircle, ShieldCheck, Trash2 } from "lucide-react";

import { useRegistryChange } from "../../api/hooks";
import { ApiError } from "../../api/client";
import { Button } from "../ui/button";
import { ROW_GRID_ADMIN, ROW_GRID_READONLY } from "./row-grid";

export function RegistryRow({
  host,
  canAct,
  onRemoved,
}: {
  host: string;
  canAct: boolean;
  onRemoved: (host: string) => void;
}) {
  const change = useRegistryChange();
  const [confirming, setConfirming] = useState(false);
  const failure = change.error instanceof ApiError ? change.error.message : null;
  const rowGrid = canAct ? ROW_GRID_ADMIN : ROW_GRID_READONLY;

  return (
    <li className="px-4 py-3 transition-colors duration-120 ease-quiet hover:bg-surface-2/40">
      <div className={rowGrid}>
        <div className="flex min-w-0 items-center gap-3">
          <span
            className="grid size-7 shrink-0 place-items-center rounded-control border border-border bg-surface-2/60 text-muted"
            aria-hidden="true"
          >
            <Container className="size-3.5" />
          </span>
          <span className="truncate font-mono text-[13px] font-medium text-fg">{host}</span>
        </div>

        <div className="min-w-0 [@media(max-width:820px)]:pl-10">
          <span className="inline-flex h-6 items-center gap-1.5 rounded-control border border-border bg-surface-2/60 px-2 font-mono text-[11px] text-muted">
            <ShieldCheck className="size-3 text-faint" aria-hidden="true" />
            Stored locally
          </span>
        </div>

        {canAct ? (
          <div className="flex items-center justify-end gap-1.5 whitespace-nowrap [@media(max-width:820px)]:justify-start [@media(max-width:820px)]:border-t [@media(max-width:820px)]:border-border/60 [@media(max-width:820px)]:pl-10 [@media(max-width:820px)]:pt-2">
            {confirming ? (
              <>
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  className="h-7 gap-1 border border-[color-mix(in_srgb,var(--color-red)_40%,var(--color-border))] bg-[color-mix(in_srgb,var(--color-red)_10%,transparent)] px-2 text-[12px] text-red hover:bg-[color-mix(in_srgb,var(--color-red)_16%,transparent)]"
                  disabled={change.isPending}
                  onClick={() =>
                    change.mutate(
                      { host },
                      {
                        onSuccess: () => onRemoved(host),
                      },
                    )
                  }
                >
                  {change.isPending ? (
                    <LoaderCircle aria-hidden="true" className="size-3.5 motion-safe:animate-spin" />
                  ) : (
                    <Trash2 aria-hidden="true" className="size-3.5" />
                  )}
                  Confirm
                </Button>
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  className="h-7 px-2 text-[12px] text-muted hover:text-fg"
                  disabled={change.isPending}
                  onClick={() => {
                    change.reset();
                    setConfirming(false);
                  }}
                >
                  Cancel
                </Button>
              </>
            ) : (
              <Button
                type="button"
                variant="ghost"
                size="sm"
                className="h-7 gap-1.5 px-2 text-[12px] text-muted hover:text-red"
                onClick={() => {
                  change.reset();
                  setConfirming(true);
                }}
              >
                <Trash2 aria-hidden="true" className="size-3.5" />
                Remove
              </Button>
            )}
          </div>
        ) : null}
      </div>

      {confirming ? (
        <p className="m-0 mt-2 pl-10 text-[11.5px] text-muted">
          Apps pulling from <code className="font-mono text-fg-2">{host}</code> will fail until credentials are added
          again.
        </p>
      ) : null}

      {failure ? (
        <p className="m-0 mt-2 pl-10 text-[11.5px] text-red" role="alert">
          {failure}
        </p>
      ) : null}
    </li>
  );
}
