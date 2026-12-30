import { Link } from "@tanstack/react-router";
import { Check, Copy, FileCode } from "@phosphor-icons/react";

import { Card, CardHeader } from "@/components/ui/card";
import type { YamlPreviewLine } from "@/lib/app-yaml";

export function YamlPreviewCard({
  preview,
  dirty,
  copied,
  onCopy,
}: {
  preview: YamlPreviewLine[];
  dirty: boolean;
  copied: boolean;
  onCopy: () => void;
}) {
  return (
    <Card className="overflow-hidden">
      <CardHeader className="flex flex-row items-center justify-between gap-2 border-b border-border px-3.5 py-2.5">
        <div className="flex min-w-0 items-center gap-1.5">
          <FileCode aria-hidden="true" className="size-3.5 shrink-0 text-muted" />
          <span className="truncate text-[12px] font-semibold text-fg">apps.yaml preview</span>
        </div>

        <button
          type="button"
          onClick={onCopy}
          disabled={preview.length === 0}
          title="Copy generated YAML block"
          className="inline-flex h-6 shrink-0 items-center gap-1 rounded-control border border-transparent px-1.5 text-[11px] text-muted transition-colors hover:border-border hover:bg-surface-2 hover:text-fg disabled:pointer-events-none disabled:opacity-40"
        >
          {copied ? (
            <Check aria-hidden="true" className="size-3 text-green" />
          ) : (
            <Copy aria-hidden="true" className="size-3" />
          )}
          <span>{copied ? "Copied" : "Copy"}</span>
        </button>
      </CardHeader>

      <div className="max-h-[22rem] overflow-y-auto bg-surface-2/50 py-2.5 font-mono text-[11px] leading-[1.7]">
        {preview.map((item, idx) => (
          <div
            key={`${idx}-${item.line}`}
            className={`whitespace-pre-wrap break-words px-3.5 ${
              item.changed ? "border-l-2 border-amber bg-amber-soft text-fg" : "text-fg-2"
            }`}
            title={item.line}
          >
            {item.line}
          </div>
        ))}
      </div>

      <div className="flex items-center justify-between gap-2 border-t border-border bg-surface px-3.5 py-2 text-[11px] text-muted">
        <span>{dirty ? "Changed lines highlighted" : "Matches current spec"}</span>

        <Link to="/spec" className="shrink-0 font-mono text-muted underline-offset-4 hover:text-fg hover:underline">
          raw
        </Link>
      </div>
    </Card>
  );
}
