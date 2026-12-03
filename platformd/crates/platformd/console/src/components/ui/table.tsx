import * as React from "react";

import { cn } from "@/lib/utils";

export const tableWrapClass =
  "overflow-hidden [@media(max-width:720px)]:[&_table]:block [@media(max-width:720px)]:[&_thead]:hidden [@media(max-width:720px)]:[&_tbody]:block [@media(max-width:720px)]:[&_tr]:block [@media(max-width:720px)]:[&_td]:flex [@media(max-width:720px)]:[&_td]:w-full [@media(max-width:720px)]:[&_td]:items-baseline [@media(max-width:720px)]:[&_td]:justify-between [@media(max-width:720px)]:[&_td]:gap-4 [@media(max-width:720px)]:[&_td]:border-0 [@media(max-width:720px)]:[&_td]:px-0 [@media(max-width:720px)]:[&_td]:py-[0.18rem] [@media(max-width:720px)]:[&_td]:text-left [@media(max-width:720px)]:[&_td]:before:content-[attr(data-label)] [@media(max-width:720px)]:[&_td]:before:text-[10.5px] [@media(max-width:720px)]:[&_td]:before:font-semibold [@media(max-width:720px)]:[&_td]:before:tracking-[0.06em] [@media(max-width:720px)]:[&_td]:before:uppercase [@media(max-width:720px)]:[&_td]:before:text-faint [@media(max-width:720px)]:[&_tbody_tr]:p-[0.85rem_0.9rem] [@media(max-width:720px)]:[&_tbody_tr+tr]:border-t [@media(max-width:720px)]:[&_tbody_tr+tr]:border-border";

function Table({ className, ...props }: React.ComponentProps<"table">) {
  return (
    <div data-slot="table-wrapper" className="w-full">
      <table
        data-slot="table"
        className={cn("w-full border-collapse", className)}
        {...props}
      />
    </div>
  );
}

function TableHeader({ className, ...props }: React.ComponentProps<"thead">) {
  return <thead data-slot="table-header" className={cn(className)} {...props} />;
}

function TableBody({ className, ...props }: React.ComponentProps<"tbody">) {
  return <tbody data-slot="table-body" className={cn(className)} {...props} />;
}

function TableRow({ className, ...props }: React.ComponentProps<"tr">) {
  return (
    <tr
      data-slot="table-row"
      className={cn(
        "transition-colors duration-100 ease-quiet hover:bg-surface-2",
        className,
      )}
      {...props}
    />
  );
}

function TableHead({ className, ...props }: React.ComponentProps<"th">) {
  return (
    <th
      data-slot="table-head"
      className={cn(
        "whitespace-nowrap border-b border-border bg-surface-2 px-[0.9rem] py-[0.45rem] text-left text-[11px] font-medium tracking-[0.02em] text-muted",
        className,
      )}
      {...props}
    />
  );
}

function TableCell({ className, ...props }: React.ComponentProps<"td">) {
  return (
    <td
      data-slot="table-cell"
      className={cn(
        "overflow-[anywhere] border-b border-border px-[0.9rem] py-[0.55rem] align-middle last:border-b-0",
        className,
      )}
      {...props}
    />
  );
}

export { Table, TableBody, TableCell, TableHead, TableHeader, TableRow };
