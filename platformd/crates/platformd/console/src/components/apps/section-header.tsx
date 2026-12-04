export function SectionHeader({ title, count }: { title: string; count?: number }) {
  return (
    <div className="mb-2.5 flex items-center gap-2">
      <h2 className="m-0 text-[13px] font-medium tracking-[-0.01em] text-fg">{title}</h2>
      {typeof count === "number" ? (
        <span className="inline-flex h-4.5 min-w-4.5 items-center justify-center rounded-full border border-border bg-surface-2 px-1.5 font-mono text-[10.5px] tabular-nums text-muted">
          {count}
        </span>
      ) : null}
    </div>
  );
}
