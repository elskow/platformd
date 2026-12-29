import * as React from "react";

import { cn } from "@/lib/utils";

function Textarea({ className, ...props }: React.ComponentProps<"textarea">) {
  return (
    <textarea
      data-slot="textarea"
      className={cn(
        "min-h-20 w-full rounded-control border border-border-strong bg-surface px-2.5 py-2 text-[13px] leading-[1.55] text-fg [font:inherit] transition-colors duration-150 ease-quiet hover:border-fg-2/40 placeholder:text-faint disabled:cursor-not-allowed disabled:border-border disabled:bg-surface-2 disabled:text-muted",
        className,
      )}
      {...props}
    />
  );
}

export { Textarea };
