import { ArrowsClockwise } from "@phosphor-icons/react";
import { Link } from "@tanstack/react-router";
import * as React from "react";
import { createPortal } from "react-dom";

import { useIsDesktop, useSheetHeaderSlots } from "@/components/sheet-header";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";

export function PageStack({
  className,
  viewportFit = false,
  ...props
}: React.ComponentProps<"div"> & { viewportFit?: boolean }) {
  return (
    <div
      className={cn(
        "flex min-w-0 w-full flex-col gap-5 sm:gap-6",
        viewportFit &&
          "[@media(min-width:821px)]:max-h-[calc(100dvh-9.75rem)] [@media(min-width:821px)]:overflow-hidden",
        className,
      )}
      {...props}
    />
  );
}

export function PageHead({
  className,
  ...props
}: React.ComponentProps<"div">) {
  return (
    <div
      className={cn(
        "flex flex-wrap items-start justify-between gap-3 sm:gap-4",
        className,
      )}
      {...props}
    />
  );
}

export type BreadcrumbItem = {
  label: string;
  to?: string;
  params?: Record<string, string>;
  mono?: boolean;
};

export function PageBreadcrumb({
  items,
  className,
}: {
  items: BreadcrumbItem[];
  className?: string;
}) {
  const slots = useSheetHeaderSlots();
  const isDesktop = useIsDesktop();
  const usePortal = Boolean(isDesktop && slots?.breadcrumbSlot);

  React.useEffect(() => {
    if (!usePortal || !slots) return;
    return slots.registerBreadcrumb();
  }, [slots, usePortal]);

  const nav = (
    <nav
      aria-label="Breadcrumb"
      className={cn(
        "flex min-w-0 flex-wrap items-center gap-x-1.5 gap-y-1 text-[13px] text-muted",
        usePortal ? "mb-0 font-normal" : "mb-1.5 text-[12px]",
        className,
      )}
    >
      {items.map((item, index) => {
        const isLast = index === items.length - 1;
        return (
          <React.Fragment key={`${item.label}-${index}`}>
            {index > 0 ? (
              <span aria-hidden="true" className="text-faint">
                /
              </span>
            ) : null}
            {item.to && !isLast ? (
              <Link
                to={item.to}
                params={item.params}
                className={cn(
                  "min-w-0 truncate text-muted no-underline transition-colors hover:text-fg",
                  item.mono && "font-mono",
                )}
              >
                {item.label}
              </Link>
            ) : (
              <span
                className={cn(
                  "min-w-0 truncate",
                  isLast ? "font-medium text-fg" : "text-muted",
                  item.mono && "font-mono",
                )}
              >
                {item.label}
              </span>
            )}
          </React.Fragment>
        );
      })}
    </nav>
  );

  if (usePortal && slots?.breadcrumbSlot) {
    return createPortal(nav, slots.breadcrumbSlot);
  }
  return nav;
}

export function PageSub({ className, ...props }: React.ComponentProps<"p">) {
  return (
    <p
      className={cn("mb-0 mt-1 max-w-[65ch] text-[13px] leading-relaxed text-muted", className)}
      {...props}
    />
  );
}

export function PageActions({ className, ...props }: React.ComponentProps<"div">) {
  const slots = useSheetHeaderSlots();
  const isDesktop = useIsDesktop();
  const content = (
    <div
      className={cn("flex flex-wrap items-center gap-2", className)}
      {...props}
    />
  );

  if (isDesktop && slots?.actionsSlot) {
    return createPortal(content, slots.actionsSlot);
  }
  return content;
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
        "rounded-card border border-dashed border-border-strong bg-bg/50 px-6 py-10 text-center text-muted",
        className,
      )}
    >
      {icon ? <span className="mb-2.5 flex justify-center text-faint">{icon}</span> : null}
      <p className="m-0 text-[14px] font-semibold text-fg">{title}</p>
      {hint ? (
        <p className="mx-auto mb-0 mt-1.5 max-w-[34rem] text-[12px] leading-relaxed text-muted">
          {hint}
        </p>
      ) : null}
      {action ? <div className="mt-4 flex flex-wrap justify-center gap-2">{action}</div> : null}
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
          <ArrowsClockwise aria-hidden="true" />
          Try again
        </Button>
      }
    />
  );
}
