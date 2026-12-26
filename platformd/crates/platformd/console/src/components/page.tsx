import * as React from "react";
import { RotateCw } from "lucide-react";

import { cn } from "@/lib/utils";
import { Button } from "@/components/ui/button";

export function PageHead({
  className,
  ...props
}: React.ComponentProps<"div">) {
  return (
    <div
      className={cn(
        "mb-[1.4rem] flex flex-wrap items-start justify-between gap-4",
        className,
      )}
      {...props}
    />
  );
}

export function PageSub({ className, ...props }: React.ComponentProps<"p">) {
  return (
    <p className={cn("mb-0 mt-[0.2rem] text-[13px] text-muted", className)} {...props} />
  );
}

export function PageActions({ className, ...props }: React.ComponentProps<"div">) {
  return <div className={cn("flex flex-wrap items-center gap-2", className)} {...props} />;
}

export function EmptyState({
  title,
  hint,
  action,
  icon,
  className,
}: {
  title: string;
  hint?: React.ReactNode;
  action?: React.ReactNode;
  icon?: React.ReactNode;
  className?: string;
}) {
  return (
    <div
      className={cn(
        "rounded-control border border-dashed border-border-strong bg-surface px-6 py-[2.25rem] text-center text-muted",
        className,
      )}
    >
      {icon ? <span className="mb-2 flex justify-center text-muted">{icon}</span> : null}
      <p className="m-[0.25rem_0] text-[13px] font-semibold text-fg">{title}</p>
      {hint ? (
        <p className="mx-auto mb-0 mt-[0.35rem] max-w-[34rem] text-[12.5px] leading-[1.6]">
          {hint}
        </p>
      ) : null}
      {action ? <div className="mt-[0.9rem] flex justify-center gap-2">{action}</div> : null}
    </div>
  );
}

export function RetryEmpty({
  message,
  onRetry,
}: {
  message: string;
  onRetry: () => void;
}) {
  return (
    <EmptyState
      title={message}
      action={
        <Button type="button" onClick={onRetry}>
          <RotateCw aria-hidden="true" />
          Try again
        </Button>
      }
    />
  );
}
