import * as React from "react";

import { cn } from "@/lib/utils";

function Input({ className, type, ...props }: React.ComponentProps<"input">) {
  return (
    <input
      type={type}
      data-slot="input"
      className={cn(
        "h-8 w-full rounded-control border border-border-strong bg-bg px-2.5 py-1.5 text-[13px] text-fg [font:inherit] transition-[color,background-color,border-color,box-shadow] duration-150 ease-quiet hover:border-fg-2/40 focus-visible:border-fg-2/70 focus-visible:outline-none focus-visible:ring-[3px] focus-visible:ring-fg/12 file:border-0 file:bg-transparent file:text-[12px] file:font-medium placeholder:text-faint disabled:cursor-not-allowed disabled:border-border disabled:bg-surface-2 disabled:text-muted",
        className,
      )}
      {...props}
    />
  );
}

export { Input };
