import { AlertTriangle, Check, Copy, Eye, EyeOff, KeyRound, Lock, Maximize2, Minimize2, WrapText } from "lucide-react";

interface EnvCardHeaderProps {
  name: string;
  entryCount: number;
  lineCount: number;
  canOperate: boolean;
  dirty: boolean;
  hasSyntaxWarning: boolean;
  masked: boolean;
  onToggleMasked: () => void;
  copied: boolean;
  onCopy: () => void;
  lineWrapping: boolean;
  onToggleLineWrapping: () => void;
  isExpanded: boolean;
  onToggleExpanded: () => void;
}

export function EnvCardHeader({
  name,
  entryCount,
  lineCount,
  canOperate,
  dirty,
  hasSyntaxWarning,
  masked,
  onToggleMasked,
  copied,
  onCopy,
  lineWrapping,
  onToggleLineWrapping,
  isExpanded,
  onToggleExpanded,
}: EnvCardHeaderProps) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-3 border-b border-border px-4 py-2.5">
      <div className="flex flex-wrap items-center gap-2">
        <KeyRound aria-hidden="true" className="size-4 text-muted" />
        <span className="font-mono text-[13px] font-semibold text-fg">{name}.env</span>
        <span className="inline-flex h-5 items-center rounded-full border border-border bg-surface-2 px-2 font-mono text-[11px] text-muted">
          {entryCount} {entryCount === 1 ? "var" : "vars"}
        </span>
        <span className="hidden h-5 items-center rounded-full border border-border bg-surface-2 px-2 font-mono text-[11px] text-muted sm:inline-flex">
          {lineCount} {lineCount === 1 ? "line" : "lines"}
        </span>

        {!canOperate ? (
          <span className="inline-flex h-5 items-center gap-1.5 rounded-full border border-border bg-surface-2/70 px-2 text-[11px] text-muted">
            <Lock aria-hidden="true" className="size-3 text-faint" />
            Read-only
          </span>
        ) : dirty ? (
          <span className="inline-flex h-5 items-center gap-1.5 rounded-full border border-amber-500/30 bg-amber-500/10 px-2 text-[11px] font-medium text-amber-700 dark:text-amber-300">
            <span className="size-1.5 rounded-full bg-amber-500" />
            Unsaved changes
          </span>
        ) : (
          <span className="inline-flex h-5 items-center gap-1.5 rounded-full border border-border bg-surface-2/70 px-2 text-[11px] text-muted">
            <span className="size-1.5 rounded-full bg-green" />
            Synced with disk
          </span>
        )}

        {hasSyntaxWarning ? (
          <span className="inline-flex h-5 items-center gap-1 rounded-full border border-amber-500/30 bg-amber-500/10 px-2 text-[11px] font-medium text-amber-700 dark:text-amber-300">
            <AlertTriangle aria-hidden="true" className="size-3" />
            Check syntax
          </span>
        ) : null}
      </div>

      <div className="flex items-center gap-1">
        <button
          type="button"
          onClick={onToggleMasked}
          aria-pressed={masked}
          title={masked ? "Reveal all secret values" : "Mask values on inactive lines while editing"}
          className={`inline-flex h-7 items-center gap-1 rounded-md border px-2 text-[11.5px] transition-colors ${
            masked
              ? "border-border bg-surface-2 text-fg"
              : "border-transparent text-muted hover:border-border hover:bg-surface-2 hover:text-fg"
          }`}
        >
          {masked ? (
            <Eye aria-hidden="true" className="size-3.5" />
          ) : (
            <EyeOff aria-hidden="true" className="size-3.5" />
          )}
          <span>{masked ? "Reveal" : "Mask"}</span>
        </button>

        <button
          type="button"
          onClick={onCopy}
          aria-label="Copy secrets file contents"
          title="Copy raw KEY=value contents"
          className="inline-flex h-7 items-center gap-1 rounded-md border border-transparent px-2 text-[11.5px] text-muted transition-colors hover:border-border hover:bg-surface-2 hover:text-fg"
        >
          {copied ? (
            <Check aria-hidden="true" className="size-3.5 text-green" />
          ) : (
            <Copy aria-hidden="true" className="size-3.5" />
          )}
          <span>{copied ? "Copied" : "Copy"}</span>
        </button>

        <button
          type="button"
          onClick={onToggleLineWrapping}
          aria-pressed={lineWrapping}
          title="Toggle soft line wrapping"
          className={`inline-flex h-7 items-center gap-1 rounded-md border px-2 text-[11.5px] transition-colors ${
            lineWrapping
              ? "border-border bg-surface-2 text-fg"
              : "border-transparent text-muted hover:border-border hover:bg-surface-2 hover:text-fg"
          }`}
        >
          <WrapText aria-hidden="true" className="size-3.5" />
          <span className="hidden sm:inline">Wrap</span>
        </button>

        <button
          type="button"
          onClick={onToggleExpanded}
          aria-pressed={isExpanded}
          title={isExpanded ? "Exit focus mode (Esc)" : "Expand editor"}
          className="inline-flex size-7 items-center justify-center rounded-md border border-transparent text-muted transition-colors hover:border-border hover:bg-surface-2 hover:text-fg"
        >
          {isExpanded ? (
            <Minimize2 aria-hidden="true" className="size-3.5" />
          ) : (
            <Maximize2 aria-hidden="true" className="size-3.5" />
          )}
        </button>
      </div>
    </div>
  );
}
