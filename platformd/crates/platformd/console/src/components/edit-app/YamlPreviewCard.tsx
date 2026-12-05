import { Link } from "@tanstack/react-router";
import { Check, Copy, FileCode2 } from "lucide-react";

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
    <Card className="overflow-hidden !p-0">
      <CardHeader className="flex flex-row items-center justify-between gap-2 border-b border-border px-3.5 py-2.5">
        <div className="flex items-center gap-1.5">
          <FileCode2 aria-hidden="true" className="size-3.5 text-muted" />
          <span className="text-[12px] font-semibold text-fg">apps.yaml preview</span>
        </div>
        <button
          type="button"
          onClick={onCopy}
          title="Copy generated YAML block"
          className="inline-flex h-6 items-center gap-1 rounded border border-transparent px-1.5 text-[11px] text-muted transition-colors hover:border-border hover:bg-surface-2 hover:text-fg"
        >
          {copied ? (
            <Check aria-hidden="true" className="size-3 text-green" />
          ) : (
            <Copy aria-hidden="true" className="size-3" />
          )}
          <span>{copied ? "Copied" : "Copy"}</span>
        </button>
      </CardHeader>

      <div className="max-h-[22rem] overflow-auto bg-surface-2/45 py-2.5 font-mono text-[11px] leading-[1.6]">
        {preview.map((item, idx) => (
          <div
            key={`${idx}-${item.line}`}
            className={`truncate px-3.5 ${
              item.changed ? "border-l-2 border-amber-500 bg-amber-500/10 text-fg" : "text-fg-2"
            }`}
            title={item.line}
          >
            {item.line}
          </div>
        ))}
      </div>

      <div className="flex items-center justify-between border-t border-border bg-surface px-3.5 py-2 text-[11px] text-muted">
        <span>{dirty ? "Changed lines highlighted" : "Matches current spec"}</span>
        <Link to="/spec" className="font-mono text-muted underline-offset-4 hover:text-fg hover:underline">
          raw
        </Link>
      </div>
    </Card>
  );
}
