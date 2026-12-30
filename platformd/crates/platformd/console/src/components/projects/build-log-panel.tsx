import { useEffect, useRef, useState } from "react";
import { Check, CircleNotch, Copy, TerminalWindow } from "@phosphor-icons/react";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";

interface BuildLogPanelProps {
  streamUrl: string | null;
  open: boolean;
  onDone?: () => void;
}

type StreamStatus = "connecting" | "streaming" | "succeeded" | "failed" | "disconnected";

const MAX_LINES = 500;

export function BuildLogPanel({ streamUrl, open, onDone }: BuildLogPanelProps) {
  const [lines, setLines] = useState<{ seq: number; line: string }[]>([]);
  const [status, setStatus] = useState<StreamStatus>("connecting");
  const [doneError, setDoneError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const seenRef = useRef<Set<number>>(new Set());
  const preRef = useRef<HTMLPreElement | null>(null);
  const stickToBottomRef = useRef(true);
  const copyTimerRef = useRef<number | null>(null);
  const onDoneRef = useRef(onDone);
  onDoneRef.current = onDone;

  useEffect(() => {
    if (!open || !streamUrl || typeof EventSource === "undefined") return;

    seenRef.current = new Set();
    stickToBottomRef.current = true;
    setLines([]);
    setStatus("connecting");
    setDoneError(null);
    setCopied(false);

    const source = new EventSource(streamUrl);
    let closed = false;

    const onOpen = () => {
      if (!closed) setStatus("streaming");
    };

    const onLog = (event: MessageEvent<string>) => {
      try {
        const parsed = JSON.parse(event.data) as { seq?: number; line?: string };
        if (typeof parsed.seq !== "number" || typeof parsed.line !== "string") return;
        if (seenRef.current.has(parsed.seq)) return;
        seenRef.current.add(parsed.seq);
        setStatus("streaming");
        setLines((prev) => {
          const next = [...prev, { seq: parsed.seq as number, line: parsed.line as string }];
          return next.length > MAX_LINES ? next.slice(next.length - MAX_LINES) : next;
        });
      } catch {
        // Ignore malformed events
      }
    };

    const onFinish = (event: MessageEvent<string>) => {
      closed = true;
      source.close();
      try {
        const parsed = JSON.parse(event.data) as { state?: string; error?: string | null };
        setStatus(parsed.state === "succeeded" ? "succeeded" : "failed");
        setDoneError(parsed.error ?? null);
      } catch {
        setStatus("failed");
      }
      onDoneRef.current?.();
    };

    const onError = () => {
      if (closed) return;
      closed = true;
      source.close();
      setStatus("disconnected");
    };

    source.addEventListener("open", onOpen);
    source.addEventListener("log", onLog as EventListener);
    source.addEventListener("done", onFinish as EventListener);
    source.addEventListener("error", onError);

    return () => {
      closed = true;
      source.removeEventListener("open", onOpen);
      source.removeEventListener("log", onLog as EventListener);
      source.removeEventListener("done", onFinish as EventListener);
      source.removeEventListener("error", onError);
      source.close();
    };
  }, [open, streamUrl]);

  useEffect(() => {
    const el = preRef.current;
    if (!el || !stickToBottomRef.current) return;
    el.scrollTop = el.scrollHeight;
  }, [lines]);

  useEffect(() => {
    return () => {
      if (copyTimerRef.current !== null) window.clearTimeout(copyTimerRef.current);
    };
  }, []);

  if (!open || !streamUrl) return null;

  const handleScroll = () => {
    const el = preRef.current;
    if (!el) return;
    stickToBottomRef.current = el.scrollHeight - el.scrollTop - el.clientHeight < 24;
  };

  const handleCopy = async () => {
    if (lines.length === 0) return;
    try {
      await navigator.clipboard.writeText(lines.map((entry) => entry.line).join("\n"));
      setCopied(true);
      if (copyTimerRef.current !== null) window.clearTimeout(copyTimerRef.current);
      copyTimerRef.current = window.setTimeout(() => setCopied(false), 1600);
    } catch {
      // Ignore clipboard failures in restricted contexts
    }
  };

  const badgeVariant: "green" | "red" | "amber" | "neutral" =
    status === "succeeded"
      ? "green"
      : status === "failed"
        ? "red"
        : status === "disconnected"
          ? "amber"
          : "neutral";

  return (
    <div className="border-t border-border bg-surface-2/30 px-4 py-3">
      <div className="mb-2 flex flex-wrap items-center justify-between gap-2">
        <span className="inline-flex items-center gap-1.5 text-[12px] font-medium text-fg-2">
          <TerminalWindow aria-hidden="true" className="size-3.5 text-muted" />
          Build log
        </span>
        <div className="flex items-center gap-2">
          {lines.length > 0 ? (
            <Button type="button" variant="default" size="xs" onClick={() => void handleCopy()}>
              {copied ? (
                <Check aria-hidden="true" className="text-green" />
              ) : (
                <Copy aria-hidden="true" />
              )}
              <span>{copied ? "Copied" : "Copy"}</span>
            </Button>
          ) : null}
          <Badge variant={badgeVariant} className="font-mono">
            {status === "connecting" || status === "streaming" ? (
              <CircleNotch aria-hidden="true" className="size-3 motion-safe:animate-spin" />
            ) : null}
            {status}
          </Badge>
        </div>
      </div>
      {doneError ? (
        <p className="m-0 mb-2 font-mono text-[11px] text-red">{doneError}</p>
      ) : null}
      <pre
        ref={preRef}
        onScroll={handleScroll}
        className="m-0 max-h-64 overflow-auto rounded-control border border-border bg-surface p-2.5 font-mono text-[12px] leading-relaxed text-fg-2 whitespace-pre-wrap break-words"
      >
        {lines.length === 0
          ? "Waiting for build output…"
          : lines.map((entry) => entry.line).join("\n")}
      </pre>
    </div>
  );
}
