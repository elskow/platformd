import { Info, Warning, X } from "@phosphor-icons/react";
import type { ReactNode } from "react";

import { cn } from "@/lib/utils";
import { Button } from "@/components/ui/button";

export function Notice({
  tone,
  onDismiss,
  className,
  children,
}: {
  tone: "notice" | "error";
  onDismiss?: () => void;
  className?: string;
  children: ReactNode;
}) {
  const failed = tone === "error";
  return (
    <div
      className={cn(
        "flex items-center justify-between gap-3 rounded-card border px-4 py-3 text-[13px]",
        failed
          ? "border-red-border bg-red-soft text-red"
          : "border-border bg-surface text-fg-2",
        className,
      )}
      role={failed ? "alert" : "status"}
    >
      <span className="flex min-w-0 items-start gap-2">
        {failed ? (
          <Warning aria-hidden="true" className="mt-0.5 size-4 shrink-0" />
        ) : (
          <Info aria-hidden="true" className="mt-0.5 size-4 shrink-0 text-muted" />
        )}
        <span className="min-w-0 leading-relaxed">{children}</span>
      </span>
      {onDismiss ? (
        <Button
          type="button"
          variant="ghost"
          size="iconSm"
          data-close
          aria-label="Dismiss"
          className={cn(
            "shrink-0",
            failed ? "text-red hover:bg-red/10 hover:text-red" : "text-muted hover:text-fg",
          )}
          onClick={onDismiss}
        >
          <X aria-hidden="true" className="size-3" weight="bold" />
        </Button>
      ) : null}
    </div>
  );
}
