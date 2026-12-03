import { Link, useLocation, useNavigate } from "@tanstack/react-router";
import { useEffect, useRef, useState } from "react";
import { ArrowLeft, Boxes, Check, Copy, CornerDownLeft, Terminal } from "lucide-react";

import { Button } from "@/components/ui/button";

type TraceLine = {
  id: number;
  kind: "cmd" | "ok" | "err" | "muted";
  text: string;
};

const QUICK_COMMANDS = ["cd /apps", "ping", "help"] as const;

export function NotFound() {
  const pathname = useLocation({ select: (location) => location.pathname });
  const navigate = useNavigate();

  const [command, setCommand] = useState("");
  const [copied, setCopied] = useState(false);
  const [history, setHistory] = useState<TraceLine[]>([]);
  const nextId = useRef(1);
  const inputRef = useRef<HTMLInputElement>(null);
  const logEndRef = useRef<HTMLDivElement>(null);

  const host = typeof window !== "undefined" ? window.location.host : "platformd.local";

  useEffect(() => {
    logEndRef.current?.scrollIntoView({ block: "nearest" });
  }, [history]);

  const appendLines = (entries: Omit<TraceLine, "id">[]) => {
    setHistory((prev) => [...prev.slice(-14), ...entries.map((entry) => ({ ...entry, id: nextId.current++ }))]);
  };

  const runCommand = (raw: string) => {
    const trimmed = raw.trim();
    if (!trimmed) return;

    const normalized = trimmed.toLowerCase();

    if (normalized === "clear") {
      setHistory([]);
      setCommand("");
      return;
    }

    if (normalized === "apps" || normalized === "cd /apps" || normalized === "/apps") {
      appendLines([
        { kind: "cmd", text: trimmed },
        { kind: "ok", text: "routing -> /apps" },
      ]);
      setCommand("");
      void navigate({ to: "/apps" });
      return;
    }

    if (normalized === "back" || normalized === "cd ..") {
      appendLines([
        { kind: "cmd", text: trimmed },
        { kind: "ok", text: "history.back()" },
      ]);
      setCommand("");
      window.history.back();
      return;
    }

    if (normalized === "ping") {
      appendLines([
        { kind: "cmd", text: trimmed },
        { kind: "ok", text: `pong from ${host} · 0.4ms · node healthy, route missing` },
      ]);
      setCommand("");
      return;
    }

    if (normalized === "help" || normalized === "?") {
      appendLines([
        { kind: "cmd", text: trimmed },
        { kind: "muted", text: "commands: apps, back, ping, clear, or any /path" },
      ]);
      setCommand("");
      return;
    }

    if (trimmed.startsWith("/")) {
      appendLines([
        { kind: "cmd", text: trimmed },
        { kind: "ok", text: `navigating -> ${trimmed}` },
      ]);
      setCommand("");
      window.location.assign(trimmed);
      return;
    }

    appendLines([
      { kind: "cmd", text: trimmed },
      { kind: "err", text: `unknown command "${trimmed}" · try "help"` },
    ]);
    setCommand("");
  };

  const copyPath = () => {
    if (typeof navigator === "undefined" || !navigator.clipboard) return;
    void navigator.clipboard.writeText(pathname).then(() => {
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1600);
    });
  };

  return (
    <div className="relative flex min-h-[calc(100vh-10rem)] items-center justify-center overflow-hidden px-6 py-12">
      <div
        aria-hidden="true"
        className="pointer-events-none absolute inset-0 bg-[radial-gradient(var(--color-border)_1px,transparent_1px)] [background-size:22px_22px] [mask-image:radial-gradient(ellipse_55%_55%_at_50%_45%,#000_35%,transparent_100%)]"
      />

      <div className="relative z-10 flex w-full max-w-[520px] flex-col items-center">
        <div
          aria-hidden="true"
          className="mt-3 select-none bg-gradient-to-b from-fg via-fg-2 to-faint/20 bg-clip-text font-mono text-[76px] font-semibold leading-none tracking-[-0.06em] text-transparent"
        >
          404
        </div>

        <h1 className="m-0 mt-2 text-[19px] font-semibold tracking-[-0.025em] text-fg">Route not found on this node</h1>
        <p className="m-0 mt-1 text-center text-[12.5px] text-muted">
          The console router could not resolve the requested path.
        </p>

        <section
          aria-label="Route diagnostic terminal"
          onClick={() => inputRef.current?.focus()}
          className="mt-6 w-full overflow-hidden rounded-lg border border-border bg-bg shadow-[var(--shadow)]"
        >
          <div className="flex items-center justify-between gap-2 border-b border-border bg-surface-2/40 px-3.5 py-2">
            <div className="flex min-w-0 items-center gap-2">
              <Terminal className="size-3.5 shrink-0 text-faint" aria-hidden="true" />
              <span className="truncate font-mono text-[11.5px] font-medium text-fg-2">{host}</span>
            </div>
            <button
              type="button"
              onClick={(event) => {
                event.stopPropagation();
                copyPath();
              }}
              className="inline-flex h-6 cursor-pointer items-center gap-1 rounded-control border border-border bg-bg px-2 font-mono text-[10.5px] text-muted transition-colors duration-[120ms] ease-quiet hover:text-fg"
            >
              {copied ? (
                <>
                  <Check className="size-3 text-green" aria-hidden="true" />
                  <span>Copied</span>
                </>
              ) : (
                <>
                  <Copy className="size-3" aria-hidden="true" />
                  <span>Copy path</span>
                </>
              )}
            </button>
          </div>

          <div className="max-h-48 overflow-y-auto px-4 py-3 font-mono text-[12px] leading-relaxed">
            <div className="flex items-baseline gap-2 text-muted">
              <span className="select-none text-faint">$</span>
              <span className="truncate text-fg">GET {pathname}</span>
            </div>
            <div className="mt-1 flex items-center gap-2 text-red">
              <span className="select-none text-faint">←</span>
              <span>HTTP/1.1 404 Not Found</span>
            </div>
            <div className="flex items-center gap-2 text-faint">
              <span className="select-none">·</span>
              <span>x-platformd-route: unmatched</span>
            </div>

            {history.length > 0 ? (
              <div className="mt-2.5 flex flex-col gap-1 border-t border-border/60 pt-2.5">
                {history.map((line) => (
                  <div
                    key={line.id}
                    className={`flex items-baseline gap-2 break-all ${
                      line.kind === "cmd"
                        ? "text-fg"
                        : line.kind === "ok"
                          ? "text-green"
                          : line.kind === "err"
                            ? "text-red"
                            : "text-muted"
                    }`}
                  >
                    <span className="select-none text-faint">{line.kind === "cmd" ? "$" : "→"}</span>
                    <span>{line.text}</span>
                  </div>
                ))}
              </div>
            ) : null}
            <div ref={logEndRef} />
          </div>

          <form
            onSubmit={(event) => {
              event.preventDefault();
              runCommand(command);
            }}
            className="flex items-center gap-2 border-t border-border bg-surface-2/25 px-4 py-2"
          >
            <span className="select-none font-mono text-[12px] text-faint" aria-hidden="true">
              $
            </span>
            <input
              ref={inputRef}
              type="text"
              value={command}
              onChange={(event) => setCommand(event.target.value)}
              placeholder='Type "apps", "ping", or "/path"...'
              aria-label="Run a navigation command"
              autoComplete="off"
              spellCheck={false}
              className="h-6 min-w-0 flex-1 bg-transparent font-mono text-[12px] text-fg placeholder:text-faint focus:outline-none"
            />
            <button
              type="submit"
              aria-label="Run command"
              className="inline-flex h-6 cursor-pointer items-center gap-1 rounded-control border border-border bg-bg px-2 font-mono text-[10.5px] text-muted transition-colors duration-[120ms] ease-quiet hover:text-fg"
            >
              <CornerDownLeft className="size-3" aria-hidden="true" />
              <span>Run</span>
            </button>
          </form>
        </section>

        <div className="mt-3 flex flex-wrap items-center justify-center gap-1.5">
          <span className="text-[11px] text-faint">Try:</span>
          {QUICK_COMMANDS.map((preset) => (
            <button
              key={preset}
              type="button"
              onClick={() => runCommand(preset)}
              className="cursor-pointer rounded-control border border-border bg-bg px-2 py-0.5 font-mono text-[11px] text-muted transition-colors duration-[120ms] ease-quiet hover:bg-surface-2 hover:text-fg"
            >
              {preset}
            </button>
          ))}
        </div>

        <div className="mt-6 flex flex-wrap items-center justify-center gap-2">
          <Button
            type="button"
            variant="ghost"
            size="sm"
            className="h-8 gap-1.5 border border-border bg-bg text-[12px] text-fg-2 hover:text-fg"
            onClick={() => window.history.back()}
          >
            <ArrowLeft className="size-3.5" aria-hidden="true" />
            Go back
          </Button>

          <Button variant="primary" size="sm" className="h-8 gap-1.5 text-[12px]" asChild>
            <Link to="/apps">
              <Boxes className="size-3.5" aria-hidden="true" />
              Back to apps
            </Link>
          </Button>
        </div>
      </div>
    </div>
  );
}
