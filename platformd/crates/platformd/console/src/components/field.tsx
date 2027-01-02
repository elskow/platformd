import * as React from "react";

import { cn } from "@/lib/utils";

export function Field({
  className,
  wide,
  ...props
}: React.ComponentProps<"div"> & { wide?: boolean }) {
  return (
    <div
      className={cn(
        "flex min-w-0 max-w-[20rem] flex-1 flex-col gap-1.5 [&>span]:text-[12px] [&>span]:font-medium [&>span]:text-fg-2",
        wide && "col-span-full max-w-none basis-full",
        className,
      )}
      {...props}
    />
  );
}

export function FormGrid({ className, ...props }: React.ComponentProps<"div">) {
  return (
    <div
      className={cn(
        "grid grid-cols-[repeat(auto-fit,minmax(min(12rem,100%),1fr))] gap-4 p-4",
        className,
      )}
      {...props}
    />
  );
}

export function Hint({ className, ...props }: React.ComponentProps<"p">) {
  return (
    <p className={cn("m-0 text-[12px] leading-relaxed text-muted", className)} {...props} />
  );
}

export function FieldError({ className, ...props }: React.ComponentProps<"p">) {
  return (
    <p role="alert" className={cn("m-0 text-[12px] text-red", className)} {...props} />
  );
}
