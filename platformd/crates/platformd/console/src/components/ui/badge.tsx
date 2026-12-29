import { cva, type VariantProps } from "class-variance-authority";
import * as React from "react";

import { cn } from "@/lib/utils";

const badgeVariants = cva(
  "inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded-full border px-2 py-0.5 text-[11px] font-medium tracking-[0.02em]",
  {
    variants: {
      variant: {
        neutral: "border-border bg-surface-2 text-muted",
        green: "border-green-border bg-green-soft text-green",
        amber: "border-amber-border bg-amber-soft text-amber",
        red: "border-red-border bg-red-soft text-red",
        blue: "border-blue-border bg-blue-soft text-blue",
      },
    },
    defaultVariants: {
      variant: "neutral",
    },
  },
);

function Badge({
  className,
  variant,
  ...props
}: React.ComponentProps<"span"> & VariantProps<typeof badgeVariants>) {
  return (
    <span
      data-slot="badge"
      className={cn(badgeVariants({ variant }), className)}
      {...props}
    />
  );
}

export { Badge, badgeVariants };
