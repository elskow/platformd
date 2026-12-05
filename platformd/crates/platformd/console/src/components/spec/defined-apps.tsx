export interface ParsedAppEntry {
  name: string;
  line: number;
}

interface DefinedAppsProps {
  entries: ParsedAppEntry[];
  activeAppName: string | null;
  onJump: (line: number) => void;
}

export function DefinedApps({ entries, activeAppName, onJump }: DefinedAppsProps) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2/35 px-4 py-2">
      <div className="flex flex-wrap items-center gap-1.5">
        <span className="mr-0.5 text-[11.5px] font-medium text-muted">Apps</span>
        <span className="mr-1 inline-flex h-4.5 min-w-4.5 items-center justify-center rounded-full border border-border bg-surface px-1.5 font-mono text-[10.5px] text-muted">
          {entries.length}
        </span>
        {entries.map((entry) => {
          const isActive = activeAppName === entry.name;
          return (
            <button
              key={`${entry.name}-${entry.line}`}
              type="button"
              onClick={() => onJump(entry.line)}
              className={`inline-flex items-center gap-1.5 rounded-md border px-2 py-0.5 font-mono text-[11.5px] transition-colors ${
                isActive
                  ? "border-foreground/30 bg-surface text-foreground shadow-2xs"
                  : "border-border/80 bg-surface/60 text-muted hover:border-foreground/20 hover:bg-surface hover:text-foreground"
              }`}
              title={`Jump to ${entry.name} (line ${entry.line})`}
            >
              <span>{entry.name}</span>
              <span className="text-[10.5px] opacity-65">:{entry.line}</span>
            </button>
          );
        })}
      </div>
      <span className="hidden font-mono text-[11px] text-muted/80 sm:inline">Jump to section</span>
    </div>
  );
}
