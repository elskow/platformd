import { useCallback, useEffect, useRef, useState } from "react";
import { ArrowsClockwise, Key, Plug, Power, TerminalWindow, Trash } from "@phosphor-icons/react";

import type { AppDetail } from "@/api/client";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { VtEmulator } from "@/lib/vt-emulator";
import { buildPasteChunks, mapKeyToInput } from "@/lib/terminal-input";
import { TerminalRow } from "./terminal-row";
import { useTerminalViewport } from "./use-terminal-viewport";

type ShellOption = "auto" | "sh" | "bash" | "ash";
type ConnState = "connecting" | "connected" | "exited" | "disconnected" | "error";

const SHELL_OPTIONS: ShellOption[] = ["auto", "sh", "bash", "ash"];

function statusPill(state: ConnState, exitCode: number | null) {
  switch (state) {
    case "connected":
      return { dot: "bg-green", label: "Connected" };
    case "connecting":
      return { dot: "bg-amber", label: "Connecting…" };
    case "exited":
      return { dot: "bg-faint", label: exitCode != null ? `Exited (${exitCode})` : "Exited" };
    case "error":
      return { dot: "bg-red", label: "Error" };
    default:
      return { dot: "bg-faint", label: "Disconnected" };
  }
}

export function TerminalSection({
  app,
  canOperate,
}: {
  app: AppDetail;
  canOperate: boolean;
}) {
  const [shell, setShell] = useState<ShellOption>("auto");
  const [connState, setConnState] = useState<ConnState>("connecting");
  const [exitCode, setExitCode] = useState<number | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const emuRef = useRef<VtEmulator | null>(null);
  if (emuRef.current === null) emuRef.current = new VtEmulator(80, 24);
  const wsRef = useRef<WebSocket | null>(null);
  const resizeTimerRef = useRef<number | null>(null);

  const sendResize = useCallback((cols: number, rows: number) => {
    if (resizeTimerRef.current !== null) window.clearTimeout(resizeTimerRef.current);
    resizeTimerRef.current = window.setTimeout(() => {
      resizeTimerRef.current = null;
      const ws = wsRef.current;
      if (ws && ws.readyState === WebSocket.OPEN) {
        ws.send(JSON.stringify({ type: "resize", cols, rows }));
      }
    }, 80);
  }, []);

  const active = canOperate && app.lifecycle === "running";
  const {
    dims,
    dimsRef,
    snap,
    viewportRef,
    probeRef,
    rowHeightRef,
    scheduleRender,
    resetView,
    onScroll,
  } = useTerminalViewport(emuRef, sendResize, active);

  const sendInput = useCallback((data: string) => {
    const ws = wsRef.current;
    if (!ws || ws.readyState !== WebSocket.OPEN) return;
    ws.send(JSON.stringify({ type: "input", data }));
  }, []);

  useEffect(
    () => () => {
      if (resizeTimerRef.current !== null) window.clearTimeout(resizeTimerRef.current);
    },
    [],
  );

  useEffect(() => {
    if (!canOperate || app.lifecycle !== "running") return;
    const emu = new VtEmulator(dimsRef.current.cols, dimsRef.current.rows);
    emuRef.current = emu;
    resetView();
    setConnState("connecting");
    setExitCode(null);
    setErrorMsg(null);

    const protocol = window.location.protocol === "https:" ? "wss:" : "ws:";
    const url = `${protocol}//${window.location.host}/api/apps/${encodeURIComponent(app.name)}/terminal?shell=${shell}&cols=${dimsRef.current.cols}&rows=${dimsRef.current.rows}`;
    const ws = new WebSocket(url);
    ws.binaryType = "arraybuffer";
    wsRef.current = ws;
    const decoder = new TextDecoder("utf-8");

    let closedByServer = false;
    let errored = false;
    ws.onopen = () => {
      setConnState("connected");
      viewportRef.current?.focus();
    };
    ws.onmessage = (event) => {
      if (event.data instanceof ArrayBuffer) {
        const text = decoder.decode(new Uint8Array(event.data), { stream: true });
        if (text) {
          emu.write(text);
          scheduleRender();
        }
        return;
      }
      if (typeof event.data === "string") {
        try {
          const msg = JSON.parse(event.data) as { type: string; code?: number | null; message?: string };
          if (msg.type === "exit") {
            closedByServer = true;
            setExitCode(msg.code ?? null);
            setConnState("exited");
          } else if (msg.type === "error") {
            closedByServer = true;
            setErrorMsg(msg.message ?? "Terminal error.");
            setConnState("error");
          }
        } catch {
          emu.write(event.data);
          scheduleRender();
        }
      }
    };
    ws.onerror = () => {
      if (!closedByServer) {
        errored = true;
        setErrorMsg("Could not connect to container terminal.");
        setConnState("error");
      }
    };
    ws.onclose = () => {
      wsRef.current = null;
      if (!closedByServer && !errored) setConnState("disconnected");
    };

    return () => {
      ws.onclose = null;
      ws.onerror = null;
      ws.onmessage = null;
      ws.close();
      wsRef.current = null;
    };
  }, [app.name, app.lifecycle, canOperate, shell, attempt, dimsRef, resetView, scheduleRender, viewportRef]);

  const clearTerminal = useCallback(() => {
    if (connState === "connected") {
      sendInput("\x0c");
    } else if (emuRef.current && !emuRef.current.inAltScreen()) {
      emuRef.current.clear();
      resetView();
    }
    viewportRef.current?.focus();
  }, [connState, resetView, sendInput, viewportRef]);

  const pill = statusPill(connState, exitCode);
  const canType = connState === "connected";

  if (!canOperate) {
    return (
      <Card className="mt-4 flex min-h-0 flex-1 flex-col">
        <CardContent className="flex min-h-0 flex-1 flex-col items-center justify-center bg-surface-2/30 px-6 py-10 text-center">
          <div className="mb-2.5 flex size-9 items-center justify-center rounded-full border border-border bg-surface text-muted">
            <Key aria-hidden="true" className="size-4" />
          </div>
          <p className="m-0 text-[13px] font-medium text-fg">Operator access required</p>
          <p className="m-0 mt-1 max-w-sm text-[12px] text-muted">
            Sign in with an operator or owner account to open an interactive container shell.
          </p>
        </CardContent>
      </Card>
    );
  }

  if (app.lifecycle !== "running") {
    return (
      <Card className="mt-4 flex min-h-0 flex-1 flex-col">
        <CardContent className="flex min-h-0 flex-1 flex-col items-center justify-center bg-surface-2/30 px-6 py-10 text-center">
          <div className="mb-2.5 flex size-9 items-center justify-center rounded-full border border-border bg-surface text-muted">
            <TerminalWindow aria-hidden="true" className="size-4" />
          </div>
          <p className="m-0 text-[13px] font-medium text-fg">Container is not running</p>
          <p className="m-0 mt-1 max-w-sm text-[12px] text-muted">
            Start or wake <span className="font-mono text-fg-2">{app.name}</span> first to attach an interactive shell.
          </p>
        </CardContent>
      </Card>
    );
  }

  return (
    <Card className="mt-4 flex min-h-0 flex-1 flex-col overflow-hidden" id="terminal">
      <CardContent className="flex min-h-0 flex-1 flex-col p-0">
        <div className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-border px-4 py-2.5">
          <div className="flex flex-wrap items-center gap-2">
            <TerminalWindow aria-hidden="true" className="size-4 text-muted" />
            <span className="text-[13px] font-semibold text-fg">Shell</span>
            <span className="inline-flex h-5 items-center gap-1.5 rounded-full border border-border bg-surface-2/50 px-2 text-[11px] text-muted">
              <span className={`size-1.5 rounded-full ${pill.dot}`} />
              {pill.label}
            </span>
            <span className="hidden font-mono text-[11px] tabular-nums text-faint sm:inline">
              {dims.cols}×{dims.rows}
            </span>
          </div>

          <div className="flex flex-wrap items-center gap-1.5">
            <div
              role="group"
              aria-label="Shell binary"
              className="inline-flex items-center rounded-control border border-border bg-bg p-0.5 font-mono text-[11px]"
            >
              {SHELL_OPTIONS.map((opt) => (
                <button
                  key={opt}
                  type="button"
                  aria-pressed={shell === opt}
                  onClick={() => setShell(opt)}
                  className={`cursor-pointer rounded-[3px] px-1.5 py-0.5 transition-colors ${
                    shell === opt ? "bg-surface-2 font-medium text-fg" : "bg-transparent text-muted hover:text-fg"
                  }`}
                >
                  {opt}
                </button>
              ))}
            </div>
            <Button type="button" size="sm" disabled={!canType} onClick={() => sendInput("\x03")}>
              Ctrl+C
            </Button>
            <Button type="button" size="sm" onClick={clearTerminal}>
              <Trash aria-hidden="true" className="size-3.5" />
              <span className="hidden sm:inline">Clear</span>
            </Button>
            {canType ? (
              <Button type="button" size="sm" onClick={() => wsRef.current?.close()}>
                <Power aria-hidden="true" className="size-3.5" />
                <span>Disconnect</span>
              </Button>
            ) : (
              <Button type="button" size="sm" variant="primary" onClick={() => setAttempt((n) => n + 1)}>
                {connState === "connecting" ? (
                  <Plug aria-hidden="true" className="size-3.5" />
                ) : (
                  <ArrowsClockwise aria-hidden="true" className="size-3.5" />
                )}
                <span>Reconnect</span>
              </Button>
            )}
          </div>
        </div>

        {errorMsg ? (
          <div className="mx-4 mt-2 rounded-control border border-red-border bg-red-soft px-3 py-1.5 font-sans text-[12px] text-red">
            {errorMsg}
          </div>
        ) : null}
        <div
          ref={viewportRef}
          tabIndex={0}
          role="application"
          aria-label={`Interactive terminal for ${app.name}`}
          onKeyDown={(event) => {
            if (!canType) return;
            const payload = mapKeyToInput(event);
            if (payload === null) return;
            event.preventDefault();
            sendInput(payload);
          }}
          onPaste={(event) => {
            const text = event.clipboardData.getData("text");
            if (!text || !canType) return;
            event.preventDefault();
            const bracketed = emuRef.current?.bracketedPasteEnabled() ?? false;
            for (const chunk of buildPasteChunks(text, bracketed)) sendInput(chunk);
          }}
          onScroll={onScroll}
          className="relative min-h-[140px] flex-1 overflow-auto bg-[#0d0d0c] px-3 py-2.5 font-mono text-[12.5px] leading-[1.45] text-[#ecebe6] outline-none focus-visible:ring-1 focus-visible:ring-inset focus-visible:ring-white/25"
        >
          <span
            ref={probeRef}
            aria-hidden="true"
            className="pointer-events-none invisible fixed -top-96 left-0 whitespace-pre font-mono text-[12.5px] leading-[1.45]"
          >
            MMMMMMMMMM
          </span>
          <pre
            className="m-0 whitespace-pre font-mono"
            style={{
              paddingTop: snap.startLine * rowHeightRef.current,
              paddingBottom:
                Math.max(0, snap.totalLines - snap.startLine - snap.lines.length) *
                rowHeightRef.current,
            }}
          >
            {snap.lines.map((row, rowIdx) => {
              const absoluteRow = snap.startLine + rowIdx;
              const showCursor =
                canType && snap.cursorVisible && absoluteRow === snap.cursorY;
              return (
                <TerminalRow
                  key={absoluteRow}
                  row={row}
                  cursorCol={showCursor ? snap.cursorX : null}
                  rowHeight={rowHeightRef.current}
                />
              );
            })}
          </pre>
        </div>

        <div className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-t border-border bg-surface px-4 py-2 text-[12px] text-muted">
          <span className="font-mono text-[11px]">systemd-app-{app.name}</span>
          <span className="text-[11px] text-faint">Click viewport to type · Ctrl+C copies when text is selected</span>
        </div>
      </CardContent>
    </Card>
  );
}
