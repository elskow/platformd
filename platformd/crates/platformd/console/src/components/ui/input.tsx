import * as React from "react";

import { cn } from "@/lib/utils";

function Input({ className, type, ...props }: React.ComponentProps<"input">) {
  return (
    <input
      type={type}
      data-slot="input"
      className={cn(
        "h-[30px] w-full rounded-control border border-border-strong bg-surface px-[0.55rem] py-[0.3rem] text-[12.5px] text-fg [font:inherit] file:border-0 file:bg-transparent file:text-[12px] file:font-medium placeholder:text-muted disabled:cursor-not-allowed disabled:border-border disabled:bg-surface-2 disabled:text-muted",
        className,
      )}
      {...props}
    />
  );
}

export { Input };
