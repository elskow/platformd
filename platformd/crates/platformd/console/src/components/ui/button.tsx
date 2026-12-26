import { Slot } from "@radix-ui/react-slot";
import { cva, type VariantProps } from "class-variance-authority";
import * as React from "react";

import { cn } from "@/lib/utils";

const buttonVariants = cva(
  "inline-flex cursor-pointer items-center justify-center gap-1.5 whitespace-nowrap rounded-control text-[12.5px] font-medium no-underline transition-colors duration-[120ms] ease-quiet disabled:cursor-not-allowed disabled:opacity-50 [&_svg]:pointer-events-none [&_svg]:size-4 [&_svg]:shrink-0",
  {
    variants: {
      variant: {
        default:
          "border border-border bg-surface text-fg hover:border-border-strong hover:bg-surface-2",
        primary: "border border-accent bg-accent text-accent-fg hover:bg-accent",
        destructive:
          "border border-transparent bg-red text-accent-fg hover:bg-red disabled:opacity-50",
        dangerQuiet:
          "border border-border bg-transparent text-red hover:border-red hover:bg-transparent",
        ghost: "border-0 bg-transparent text-muted hover:text-fg",
        link: "border-0 bg-transparent p-0 text-muted hover:bg-transparent hover:text-fg hover:underline",
      },
      size: {
        default: "h-8 px-[0.75rem] [@media(max-width:820px)]:min-h-10",
        sm: "h-7 px-[0.6rem] text-[12px] [@media(max-width:820px)]:min-h-10",
        icon: "h-8 w-8 p-0 [@media(max-width:820px)]:min-h-10 [@media(max-width:820px)]:min-w-10",
        link: "h-auto p-0 text-[12px]",
      },
    },
    defaultVariants: {
      variant: "default",
      size: "default",
    },
  },
);

function Button({
  className,
  variant,
  size,
  asChild = false,
  ...props
}: React.ComponentProps<"button"> &
  VariantProps<typeof buttonVariants> & {
    asChild?: boolean;
  }) {
  const Comp = asChild ? Slot : "button";
  return (
    <Comp
      data-slot="button"
      className={cn(buttonVariants({ variant, size, className }))}
      {...props}
    />
  );
}

export { Button, buttonVariants };
