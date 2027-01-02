import { Link } from "@tanstack/react-router";
import { useEffect, useMemo, useRef, useState } from "react";
import { ArrowsClockwise, Check, CircleNotch, Copy, Key, MagnifyingGlass, Pause, PencilSimple, Play, TerminalWindow, TextIndent, X } from "@phosphor-icons/react";

import type { AppDetail } from "../../api/client";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Tooltip } from "@/components/ui/tooltip";

export function LogsSection({
  app,
  paused,
  logLines = 200,
  onLogLinesChange,
  onToggle,
  canOperate,
  onRetry,
  retrying,
}: {
  app: AppDetail;
  paused: boolean;
  logLines?: 50 | 200 | 500;
  onLogLinesChange?: (lines: 50 | 200 | 500) => void;
  onToggle: () => void;
  canOperate: boolean;
  onRetry: () => void;
  retrying: boolean;
}) {
  const [filter, setFilter] = useState("");
  const [copied, setCopied] = useState(false);
  const [lineWrapping, setLineWrapping] = useState(true);
  const [streamedLogs, setStreamedLogs] = useState<AppDetail["logs"] | null>(null);
  const [sseConnected, setSseConnected] = useState(false);
  const copyTimerRef = useRef<number | null>(null);

  useEffect(() => {
    return () => {
      if (copyTimerRef.current !== null) {
        window.clearTimeout(copyTimerRef.current);
      }
    };
  }, []);

  useEffect(() => {
    setStreamedLogs(null);
  }, [app.name, logLines]);

  useEffect(() => {
    if (paused || !app.logs_visible || typeof EventSource === "undefined") {
      setSseConnected(false);
      return;
    }
    const source = new EventSource(
      `/api/apps/${encodeURIComponent(app.name)}/logs/stream?lines=${logLines}`,
    );
    const buffer: AppDetail["logs"] = [];
    let flushTimer: number | null = null;
    const flush = () => {
      flushTimer = null;
      setStreamedLogs([...buffer]);
    };
    const onOpen = () => {
      buffer.length = 0;
      if (flushTimer !== null) {
        window.clearTimeout(flushTimer);
        flushTimer = null;
      }
      setSseConnected(true);
    };
    const onError = () => setSseConnected(false);
    const onLog = (event: MessageEvent<string>) => {
      try {
        const parsed = JSON.parse(event.data) as AppDetail["logs"][number];
        buffer.push(parsed);
        if (buffer.length > logLines) {
          buffer.splice(0, buffer.length - logLines);
        }
        if (flushTimer === null) {
          flushTimer = window.setTimeout(flush, 100);
        }
      } catch {
        return;
      }
    };
    source.addEventListener("open", onOpen);
    source.addEventListener("error", onError);
    source.addEventListener("log", onLog as EventListener);
    return () => {
      if (flushTimer !== null) {
        window.clearTimeout(flushTimer);
      }
      source.removeEventListener("open", onOpen);
      source.removeEventListener("error", onError);
      source.removeEventListener("log", onLog as EventListener);
      source.close();
      setSseConnected(false);
    };
  }, [app.name, app.logs_visible, logLines, paused]);

  const activeLogs = streamedLogs ?? app.logs;

  const visibleLogs = useMemo(() => {
    const q = filter.trim().toLowerCase();
    const indexed = activeLogs.map((line, idx) => ({ line, number: idx + 1 }));
    indexed.reverse();

    if (!q) return indexed;

    return indexed.filter(
      ({ line }) => line.message.toLowerCase().includes(q) || line.timestamp.toLowerCase().includes(q),
    );
  }, [activeLogs, filter]);

  const copyLogs = () => {
    if (typeof navigator === "undefined" || !navigator.clipboard || visibleLogs.length === 0) {
      return;
    }

    const text = visibleLogs.map(({ line }) => `[${line.timestamp}] ${line.message}`).join("\n");

    void navigator.clipboard.writeText(text).then(() => {
      setCopied(true);
      if (copyTimerRef.current !== null) window.clearTimeout(copyTimerRef.current);
      copyTimerRef.current = window.setTimeout(() => setCopied(false), 1600);
    });
  };

  const hasLogs = app.logs_visible && activeLogs.length > 0;

  return (
    <Card className="mt-4 flex min-h-0 flex-1 flex-col" id="logs">
      <CardContent className="flex min-h-0 flex-1 flex-col p-0">
        {/* Fixed toolbar */}
        <div className="flex shrink-0 flex-wrap items-center justify-between gap-3 border-b border-border px-4 py-2.5">
          <div className="flex flex-wrap items-center gap-2">
            <TerminalWindow aria-hidden="true" className="size-4 text-muted" />

            <span className="text-[13px] font-semibold text-fg">Recent logs</span>

            <span className="inline-flex h-5 items-center rounded-full border border-border bg-surface-2 px-2 font-mono text-[11px] text-muted">
              {activeLogs.length} {activeLogs.length === 1 ? "line" : "lines"}
            </span>

            {app.logs_visible ? (
              paused ? (
                <span className="inline-flex h-5 items-center gap-1.5 rounded-full border border-border bg-surface-2/50 px-2 text-[11px] text-muted">
                  <span className="size-1.5 rounded-full bg-faint" />
                  Paused
                </span>
              ) : (
                <span className="inline-flex h-5 items-center gap-1.5 rounded-full border border-border bg-surface-2/50 px-2 text-[11px] text-muted">
                  <span className="size-1.5 rounded-full bg-green" />
                  {sseConnected ? "Live · SSE" : "Live"}
                </span>
              )
            ) : null}
          </div>

          {app.logs_visible ? (
            <div className="flex flex-wrap items-center gap-1.5">
              {onLogLinesChange ? (
                <div
                  role="group"
                  aria-label="Log lines count"
                  className="inline-flex items-center rounded-control border border-border bg-bg p-0.5 font-mono text-[11px]"
                >
                  {([50, 200, 500] as const).map((count) => (
                    <button
                      key={count}
                      type="button"
                      aria-pressed={logLines === count}
                      onClick={() => onLogLinesChange(count)}
                      className={`cursor-pointer rounded-[3px] px-1.5 py-0.5 transition-colors ${
                        logLines === count
                          ? "bg-surface-2 font-medium text-fg"
                          : "bg-transparent text-muted hover:text-fg"
                      }`}
                    >
                      {count}
                    </button>
                  ))}
                </div>
              ) : null}

              <div className="relative w-44 sm:w-56">
                <MagnifyingGlass
                  className="pointer-events-none absolute left-2.5 top-1/2 size-3.5 -translate-y-1/2 text-faint"
                  aria-hidden="true"
                />

                <input
                  type="search"
                  value={filter}
                  onChange={(e) => setFilter(e.target.value)}
                  disabled={activeLogs.length === 0}
                  placeholder="Filter logs…"
                  aria-label="Filter log lines"
                  className="h-7 w-full rounded-control border border-border-strong bg-surface pl-8 pr-7 text-[12px] text-fg placeholder:text-faint hover:border-fg-2/40 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg disabled:cursor-not-allowed disabled:opacity-50"
                />
                {filter ? (
                  <button
                    type="button"
                    aria-label="Clear log filter"
                    onClick={() => setFilter("")}
                    className="absolute right-1 top-1/2 grid size-5 -translate-y-1/2 cursor-pointer place-items-center rounded-code text-faint transition-colors hover:bg-surface-2 hover:text-fg"
                  >
                    <X aria-hidden="true" className="size-3" weight="bold" />
                  </button>
                ) : null}
              </div>

              <Tooltip content="Toggle line wrapping" side="top">
                <button
                  type="button"
                  onClick={() => setLineWrapping((prev) => !prev)}
                  aria-pressed={lineWrapping}
                  disabled={!hasLogs}
                  className={`inline-flex h-7 items-center gap-1 rounded-control border px-2 text-[12px] transition-colors disabled:pointer-events-none disabled:opacity-45 ${
                    lineWrapping
                      ? "border-border bg-surface-2 text-fg"
                      : "border-transparent text-muted hover:border-border hover:bg-surface-2 hover:text-fg"
                  }`}
                >
                  <TextIndent aria-hidden="true" className="size-3.5" />
                  <span className="hidden sm:inline">Wrap</span>
                </button>
              </Tooltip>

              <Tooltip content="Copy visible log lines" side="top">
                <button
                  type="button"
                  onClick={copyLogs}
                  disabled={!hasLogs}
                  className="inline-flex h-7 items-center gap-1 rounded-control border border-transparent px-2 text-[12px] text-muted transition-colors hover:border-border hover:bg-surface-2 hover:text-fg disabled:pointer-events-none disabled:opacity-45"
                >
                  {copied ? (
                    <Check aria-hidden="true" className="size-3.5 text-green" />
                  ) : (
                    <Copy aria-hidden="true" className="size-3.5" />
                  )}

                  <span>{copied ? "Copied" : "Copy"}</span>
                </button>
              </Tooltip>

              <span aria-hidden="true" className="mx-0.5 h-3.5 w-px bg-border" />

              <Tooltip content={paused ? "Resume live log stream" : "Pause live log stream"} side="top">
                <button
                  type="button"
                  aria-pressed={paused}
                  onClick={onToggle}
                  className="inline-flex h-7 items-center gap-1 rounded-control border border-transparent px-2 text-[12px] font-medium text-muted transition-colors hover:border-border hover:bg-surface-2 hover:text-fg"
                >
                  {paused ? (
                    <Play aria-hidden="true" className="size-3.5" />
                  ) : (
                    <Pause aria-hidden="true" className="size-3.5" />
                  )}

                  <span>{paused ? "Resume" : "Pause"}</span>
                </button>
              </Tooltip>
            </div>
          ) : null}
        </div>

        {/* Independently scrollable log viewport */}
        {!app.logs_visible ? (
          <div className="flex min-h-0 flex-1 flex-col items-center justify-center bg-surface-2/30 px-6 py-10 text-center">
            <div className="mb-2.5 flex size-9 items-center justify-center rounded-full border border-border bg-surface text-muted">
              <Key aria-hidden="true" className="size-4" />
            </div>

            <p className="m-0 text-[13px] font-medium text-fg">Operator access required</p>

            <p className="m-0 mt-1 max-w-sm text-[12px] text-muted">
              Sign in with an operator account to stream container stdout and stderr.
            </p>
          </div>
        ) : activeLogs.length === 0 ? (
          <div className="flex min-h-0 flex-1 flex-col items-center justify-center bg-surface-2/30 px-6 py-10 text-center">
            <div className="mb-2.5 flex size-9 items-center justify-center rounded-full border border-border bg-surface text-muted">
              <TerminalWindow aria-hidden="true" className="size-4" />
            </div>

            <p className="m-0 text-[13px] font-medium text-fg">No container output recorded yet</p>

            <p className="m-0 mt-1 max-w-md text-[12px] text-muted">
              {app.lifecycle === "failed"
                ? "The container exited before writing logs. Verify the image digest, registry credentials, or environment secrets, then retry."
                : "Asleep and unconfigured apps stay quiet until they receive traffic or start up."}
            </p>

            {app.lifecycle === "failed" && canOperate ? (
              <div className="mt-4 flex flex-wrap items-center justify-center gap-2">
                <Button size="sm" asChild>
                  <Link to="/apps/$name/edit" params={{ name: app.name }}>
                    <PencilSimple aria-hidden="true" />
                    Check image &amp; config
                  </Link>
                </Button>

                <Button size="sm" asChild>
                  <Link to="/apps/$name/env" params={{ name: app.name }}>
                    <Key aria-hidden="true" />
                    Inspect secrets
                  </Link>
                </Button>

                <Button type="button" size="sm" variant="primary" disabled={retrying} onClick={onRetry}>
                  {retrying ? (
                    <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
                  ) : (
                    <ArrowsClockwise aria-hidden="true" />
                  )}
                  Retry start
                </Button>
              </div>
            ) : null}
          </div>
        ) : visibleLogs.length === 0 ? (
          <div className="flex min-h-0 flex-1 flex-col items-center justify-center bg-surface-2/30 px-6 py-10 text-center">
            <p className="m-0 text-[13px] font-medium text-fg">No matching log lines</p>

            <p className="m-0 mt-1 text-[12px] text-muted">
              Nothing in the last {activeLogs.length} lines matched &ldquo;
              {filter}&rdquo;.
            </p>

            <Button type="button" size="sm" className="mt-3" onClick={() => setFilter("")}>
              Clear filter
            </Button>
          </div>
        ) : (
          <div
            className="min-h-0 flex-1 overflow-y-auto overflow-x-auto overscroll-contain bg-surface-2/30 py-2"
          >
            <div className="min-w-full font-mono text-[12px] leading-[1.6]">
              {visibleLogs.map(({ line, number }) => (
                <div
                  key={`${line.timestamp}-${number}`}
                  className="grid grid-cols-[2.5rem_minmax(0,max-content)_minmax(0,1fr)] items-baseline gap-3 px-4 py-0.5 hover:bg-fg/[0.03]"
                >
                  <span className="select-none text-right text-[11px] text-faint">{number}</span>

                  <span className="select-none whitespace-nowrap text-[11px] text-muted">{line.timestamp}</span>

                  <span
                    className={
                      lineWrapping
                        ? "min-w-0 whitespace-pre-wrap [overflow-wrap:anywhere] text-fg-2"
                        : "min-w-0 whitespace-pre text-fg-2"
                    }
                  >
                    {line.message}
                  </span>
                </div>
              ))}
            </div>
          </div>
        )}

        {/* Fixed footer */}
        {app.logs_visible ? (
          <div className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-t border-border bg-surface px-4 py-2 text-[12px] text-muted">
            <span>
              {filter.trim()
                ? `Showing ${visibleLogs.length} of ${activeLogs.length} buffered lines`
                : `Showing ${activeLogs.length} buffered ${activeLogs.length === 1 ? "line" : "lines"}`}
            </span>
          </div>
        ) : null}
      </CardContent>
    </Card>
  );
}
