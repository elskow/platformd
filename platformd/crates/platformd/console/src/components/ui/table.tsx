import * as React from "react";

import { cn } from "@/lib/utils";

export const tableWrapClass =
  "overflow-hidden [@media(max-width:720px)]:[&_table]:block [@media(max-width:720px)]:[&_thead]:hidden [@media(max-width:720px)]:[&_tbody]:block [@media(max-width:720px)]:[&_tr]:block [@media(max-width:720px)]:[&_td]:flex [@media(max-width:720px)]:[&_td]:w-full [@media(max-width:720px)]:[&_td]:items-baseline [@media(max-width:720px)]:[&_td]:justify-between [@media(max-width:720px)]:[&_td]:gap-4 [@media(max-width:720px)]:[&_td]:border-0 [@media(max-width:720px)]:[&_td]:px-0 [@media(max-width:720px)]:[&_td]:py-1 [@media(max-width:720px)]:[&_td]:text-left [@media(max-width:720px)]:[&_td]:before:content-[attr(data-label)] [@media(max-width:720px)]:[&_td]:before:text-[11px] [@media(max-width:720px)]:[&_td]:before:font-medium [@media(max-width:720px)]:[&_td]:before:tracking-[0.05em] [@media(max-width:720px)]:[&_td]:before:uppercase [@media(max-width:720px)]:[&_td]:before:text-faint [@media(max-width:720px)]:[&_tbody_tr]:px-4 [@media(max-width:720px)]:[&_tbody_tr]:py-3.5 [@media(max-width:720px)]:[&_tbody_tr+tr]:border-t [@media(max-width:720px)]:[&_tbody_tr+tr]:border-border";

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
  return (
    <tbody
      data-slot="table-body"
      className={cn("[&_tr:last-child_td]:border-b-0", className)}
      {...props}
    />
  );
}

function TableRow({ className, ...props }: React.ComponentProps<"tr">) {
  return (
    <tr
      data-slot="table-row"
      className={cn(
        "transition-colors duration-150 ease-quiet hover:bg-surface-2/60",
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
        "whitespace-nowrap border-b border-border bg-surface-2/50 px-4 py-2.5 text-left text-[11px] font-medium uppercase tracking-[0.05em] text-muted",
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
        "[overflow-wrap:anywhere] border-b border-border px-4 py-3 align-middle",
        className,
      )}
      {...props}
    />
  );
}

export { Table, TableBody, TableCell, TableHead, TableHeader, TableRow };
