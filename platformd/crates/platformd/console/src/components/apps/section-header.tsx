import { Badge } from "@/components/ui/badge";

export function SectionHeader({ title, count }: { title: string; count?: number }) {
  return (
    <div className="mb-3 flex items-center gap-2">
      <h2 className="m-0 text-[13.5px] font-semibold tracking-[-0.015em] text-fg">{title}</h2>
      {typeof count === "number" ? (
        <Badge variant="neutral" className="font-mono tabular-nums">
          {count}
        </Badge>
      ) : null}
    </div>
  );
}
