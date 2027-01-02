import { Slot } from "@radix-ui/react-slot";
import { cva, type VariantProps } from "class-variance-authority";
import * as React from "react";

import { cn } from "@/lib/utils";

const buttonVariants = cva(
  "inline-flex cursor-pointer items-center justify-center gap-1.5 whitespace-nowrap rounded-control text-[13px] font-medium no-underline transition-[color,background-color,border-color,transform] duration-150 ease-quiet active:scale-[0.98] disabled:pointer-events-none disabled:cursor-not-allowed disabled:opacity-50 [&_svg]:pointer-events-none [&_svg]:size-4 [&_svg]:shrink-0",
  {
    variants: {
      variant: {
        default:
          "border border-border bg-surface text-fg hover:border-border-strong hover:bg-surface-2",
        primary:
          "border border-accent bg-accent text-accent-fg hover:border-accent-hover hover:bg-accent-hover",
        destructive:
          "border border-red bg-red text-accent-fg hover:opacity-90",
        dangerQuiet:
          "border border-border bg-surface text-red hover:border-red-border hover:bg-red-soft",
        ghost:
          "border border-transparent bg-transparent text-muted hover:bg-surface-2 hover:text-fg",
        link:
          "border-0 bg-transparent p-0 text-muted hover:bg-transparent hover:text-fg hover:underline active:scale-100",
      },
      size: {
        default: "h-8 px-3 text-[13px] [&_svg]:size-3.5 [@media(max-width:820px)]:min-h-11",
        sm: "h-7 px-2.5 text-[12px] [&_svg]:size-3.5 [@media(max-width:820px)]:min-h-11",
        xs: "h-6 px-2 text-[11px] [&_svg]:size-3 [@media(max-width:820px)]:min-h-9",
        lg: "h-9 px-3.5 text-[13px] [@media(max-width:820px)]:min-h-11",
        icon: "size-8 p-0 [@media(max-width:820px)]:min-h-11 [@media(max-width:820px)]:min-w-11",
        iconSm: "size-7 p-0 [&_svg]:size-3.5 [@media(max-width:820px)]:min-h-11 [@media(max-width:820px)]:min-w-11",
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
