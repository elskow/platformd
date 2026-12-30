import { ArrowsInSimple, ArrowsOutSimple, Check, Copy, FileCode, TextIndent } from "@phosphor-icons/react";

interface DesiredStateHeaderProps {
  path: string;
  lineCount: number;
  dirty: boolean;
  copiedPath: boolean;
  copiedYaml: boolean;
  lineWrapping: boolean;
  isExpanded: boolean;
  onCopyPath: () => void;
  onCopyYaml: () => void;
  onToggleWrapping: () => void;
  onToggleExpanded: () => void;
}

export function DesiredStateHeader({
  path,
  lineCount,
  dirty,
  copiedPath,
  copiedYaml,
  lineWrapping,
  isExpanded,
  onCopyPath,
  onCopyYaml,
  onToggleWrapping,
  onToggleExpanded,
}: DesiredStateHeaderProps) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-3 border-b border-border px-4 py-2.5">
      <div className="flex flex-wrap items-center gap-2">
        <FileCode aria-hidden="true" className="size-4 text-muted" />
        <span className="text-[13px] font-semibold text-fg">Desired state</span>
        <span className="inline-flex h-5 items-center rounded-full border border-border bg-surface-2 px-2 font-mono text-[11px] text-muted">
          {lineCount} {lineCount === 1 ? "line" : "lines"}
        </span>
        {dirty ? (
          <span className="inline-flex h-5 items-center gap-1.5 rounded-full border border-amber-border bg-amber-soft px-2 text-[11px] font-medium text-amber">
            <span className="size-1.5 rounded-full bg-amber" />
            Unsaved changes
          </span>
        ) : (
          <span className="inline-flex h-5 items-center gap-1.5 rounded-full border border-border bg-surface-2/50 px-2 text-[11px] text-muted">
            <span className="size-1.5 rounded-full bg-emerald-500" />
            Synced with disk
          </span>
        )}
      </div>

      <div className="flex min-w-0 items-center gap-1">
        <code className="mr-1 hidden max-w-[22rem] truncate font-mono text-[12px] text-muted sm:block" title={path}>
          {path}
        </code>
        <button
          type="button"
          onClick={onCopyPath}
          aria-label="Copy file path"
          title="Copy file path"
          className="inline-flex h-7 items-center gap-1 rounded-control border border-transparent px-2 text-[12px] text-muted transition-colors hover:border-border hover:bg-surface-2 hover:text-fg"
        >
          {copiedPath ? (
            <Check aria-hidden="true" className="size-3.5 text-emerald-600 dark:text-emerald-400" />
          ) : (
            <Copy aria-hidden="true" className="size-3.5" />
          )}
          <span className="hidden md:inline">{copiedPath ? "Copied path" : "Path"}</span>
        </button>

        <span aria-hidden="true" className="mx-0.5 h-3.5 w-px bg-border" />

        <button
          type="button"
          onClick={onCopyYaml}
          aria-label="Copy YAML contents"
          title="Copy YAML contents"
          className="inline-flex h-7 items-center gap-1 rounded-control border border-transparent px-2 text-[12px] text-muted transition-colors hover:border-border hover:bg-surface-2 hover:text-fg"
        >
          {copiedYaml ? (
            <Check aria-hidden="true" className="size-3.5 text-emerald-600 dark:text-emerald-400" />
          ) : (
            <Copy aria-hidden="true" className="size-3.5" />
          )}
          <span>{copiedYaml ? "Copied" : "Copy"}</span>
        </button>

        <button
          type="button"
          onClick={onToggleWrapping}
          aria-pressed={lineWrapping}
          title="Toggle soft line wrapping"
          className={`inline-flex h-7 items-center gap-1 rounded-control border px-2 text-[12px] transition-colors ${
            lineWrapping
              ? "border-border bg-surface-2 text-fg"
              : "border-transparent text-muted hover:border-border hover:bg-surface-2 hover:text-fg"
          }`}
        >
          <TextIndent aria-hidden="true" className="size-3.5" />
          <span className="hidden sm:inline">Wrap</span>
        </button>

        <button
          type="button"
          onClick={onToggleExpanded}
          aria-pressed={isExpanded}
          title={isExpanded ? "Exit focus mode (Esc)" : "Expand editor"}
          className="inline-flex size-7 items-center justify-center rounded-control border border-transparent text-muted transition-colors hover:border-border hover:bg-surface-2 hover:text-fg"
        >
          {isExpanded ? (
            <ArrowsInSimple aria-hidden="true" className="size-3.5" />
          ) : (
            <ArrowsOutSimple aria-hidden="true" className="size-3.5" />
          )}
        </button>
      </div>
    </div>
  );
}
