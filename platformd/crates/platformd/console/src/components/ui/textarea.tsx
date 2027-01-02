import * as React from "react";

import { cn } from "@/lib/utils";

function Textarea({ className, ...props }: React.ComponentProps<"textarea">) {
  return (
    <textarea
      data-slot="textarea"
      className={cn(
        "min-h-20 w-full rounded-control border border-border-strong bg-bg px-2.5 py-2 text-[13px] leading-[1.55] text-fg [font:inherit] transition-[color,background-color,border-color,box-shadow] duration-150 ease-quiet hover:border-fg-2/60 focus-visible:border-fg focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg placeholder:text-faint read-only:cursor-default read-only:border-border read-only:bg-surface-2/60 read-only:text-fg-2 disabled:cursor-not-allowed disabled:border-border disabled:bg-surface-2 disabled:text-muted [@media(max-width:820px)]:min-h-24 [@media(max-width:820px)]:text-[1rem]",
        className,
      )}
      {...props}
    />
  );
}

export { Textarea };
