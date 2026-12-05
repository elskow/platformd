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
        "flex min-w-0 flex-1 flex-col gap-[0.3rem] max-w-[18rem] [&>span]:text-[12px] [&>span]:text-muted",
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
        "grid grid-cols-[repeat(auto-fit,minmax(11rem,1fr))] gap-x-4 gap-y-3 px-4 pt-[0.9rem]",
        className,
      )}
      {...props}
    />
  );
}

export function Hint({ className, ...props }: React.ComponentProps<"p">) {
  return <p className={cn("m-0 text-[12px] text-muted", className)} {...props} />;
}

export function FieldError({ className, ...props }: React.ComponentProps<"p">) {
  return (
    <p role="alert" className={cn("m-0 text-[12px] text-red", className)} {...props} />
  );
}
