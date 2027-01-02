import * as React from "react";

import { cn } from "@/lib/utils";

function Input({ className, type, onWheel, ...props }: React.ComponentProps<"input">) {
  return (
    <input
      type={type}
      data-slot="input"
      onWheel={(event) => {
        if (type === "number" && document.activeElement === event.currentTarget) {
          event.currentTarget.blur();
        }
        onWheel?.(event);
      }}
      className={cn(
        "h-8 w-full rounded-control border border-border-strong bg-bg px-2.5 py-1.5 text-[13px] text-fg [font:inherit] transition-[color,background-color,border-color,box-shadow] duration-150 ease-quiet hover:border-fg-2/60 focus-visible:border-fg focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg file:border-0 file:bg-transparent file:text-[12px] file:font-medium placeholder:text-faint read-only:cursor-default read-only:border-border read-only:bg-surface-2/60 read-only:text-fg-2 disabled:cursor-not-allowed disabled:border-border disabled:bg-surface-2 disabled:text-muted [@media(max-width:820px)]:min-h-11 [@media(max-width:820px)]:text-[1rem]",
        className,
      )}
      {...props}
    />
  );
}

export { Input };
