import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";

import { cn } from "@/lib/utils";

type Side = "top" | "bottom";

export function Tooltip({
  content,
  side = "top",
  delayMs = 220,
  className,
  children,
}: {
  content: string;
  side?: Side;
  delayMs?: number;
  className?: string;
  children: ReactNode;
}) {
  const anchorRef = useRef<HTMLSpanElement | null>(null);
  const timerRef = useRef<number | null>(null);
  const [coords, setCoords] = useState<{ left: number; top: number; side: Side } | null>(null);

  const clearTimer = useCallback(() => {
    if (timerRef.current !== null) {
      window.clearTimeout(timerRef.current);
      timerRef.current = null;
    }
  }, []);

  const hide = useCallback(() => {
    clearTimer();
    setCoords(null);
  }, [clearTimer]);

  const showNow = useCallback(() => {
    const el = anchorRef.current;
    if (!el || !content) return;
    const rect = el.getBoundingClientRect();
    const resolvedSide: Side =
      side === "top" && rect.top < 40
        ? "bottom"
        : side === "bottom" && window.innerHeight - rect.bottom < 40
          ? "top"
          : side;
    const left = Math.min(window.innerWidth - 12, Math.max(12, rect.left + rect.width / 2));
    const top = resolvedSide === "top" ? rect.top - 6 : rect.bottom + 6;
    setCoords({ left, top, side: resolvedSide });
  }, [content, side]);

  const scheduleShow = useCallback(() => {
    clearTimer();
    timerRef.current = window.setTimeout(showNow, delayMs);
  }, [clearTimer, delayMs, showNow]);

  useEffect(() => {
    if (!coords) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") hide();
    };
    window.addEventListener("scroll", hide, true);
    window.addEventListener("resize", hide);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("scroll", hide, true);
      window.removeEventListener("resize", hide);
      window.removeEventListener("keydown", onKey);
    };
  }, [coords, hide]);

  useEffect(() => clearTimer, [clearTimer]);

  return (
    <span
      ref={anchorRef}
      className={cn("inline-flex", className)}
      onMouseEnter={scheduleShow}
      onMouseLeave={hide}
      onFocus={showNow}
      onBlur={hide}
      onPointerDown={hide}
    >
      {children}
      {coords && typeof document !== "undefined"
        ? createPortal(
            <span
              role="tooltip"
              style={{ left: coords.left, top: coords.top }}
              className={cn(
                "pointer-events-none fixed z-[90] -translate-x-1/2 whitespace-nowrap rounded-control border border-border-strong bg-surface-3 px-2 py-1 text-[12px] font-medium leading-none text-fg shadow-pop",
                coords.side === "top" ? "-translate-y-full" : "translate-y-0",
              )}
            >
              {content}
            </span>,
            document.body,
          )
        : null}
    </span>
  );
}
