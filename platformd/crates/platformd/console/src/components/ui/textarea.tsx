import * as React from "react";

import { cn } from "@/lib/utils";

function Textarea({ className, ...props }: React.ComponentProps<"textarea">) {
  return (
    <textarea
      data-slot="textarea"
      className={cn(
        "min-h-16 w-full rounded-control border border-border-strong bg-surface px-[0.55rem] py-[0.3rem] text-[12.5px] text-fg [font:inherit] placeholder:text-muted disabled:cursor-not-allowed disabled:border-border disabled:bg-surface-2 disabled:text-muted",
        className,
      )}
      {...props}
    />
  );
}

export { Textarea };
