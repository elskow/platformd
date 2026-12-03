import { Info, TriangleAlert, X } from "lucide-react";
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
  onDismiss: () => void;
  className?: string;
  children: ReactNode;
}) {
  const failed = tone === "error";
  return (
    <div
      className={cn(
        "flex items-center justify-between gap-3 rounded-control border border-border bg-surface px-[0.9rem] py-2 text-[12px] text-fg-2",
        failed && "border-red text-red",
        className,
      )}
      role={failed ? "alert" : "status"}
    >
      <span className="flex items-center gap-2">
        {failed ? (
          <TriangleAlert aria-hidden="true" className="size-4 shrink-0" />
        ) : (
          <Info aria-hidden="true" className="size-4 shrink-0" />
        )}
        <span>{children}</span>
      </span>
      <Button
        type="button"
        variant="ghost"
        size="icon"
        data-close
        aria-label="Dismiss"
        className="h-6 w-6 text-muted hover:text-fg"
        onClick={onDismiss}
      >
        <X aria-hidden="true" />
      </Button>
    </div>
  );
}
