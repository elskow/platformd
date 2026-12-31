import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";

import type { VtEmulator, VtSnapshot } from "@/lib/vt-emulator";

const OVERSCAN = 8;
const VIEWPORT_PADDING = 20;

export interface TerminalDims {
  cols: number;
  rows: number;
}

export function useTerminalViewport(
  emuRef: { current: VtEmulator | null },
  onResize: (cols: number, rows: number) => void,
  active: boolean,
) {
  const [dims, setDims] = useState<TerminalDims>({ cols: 80, rows: 24 });
  const [snap, setSnap] = useState<VtSnapshot>(() => {
    const emu = emuRef.current!;
    return emu.snapshotWindow(0, Math.min(emu.lineCount(), 24 + OVERSCAN * 2));
  });
  const viewportRef = useRef<HTMLDivElement | null>(null);
  const probeRef = useRef<HTMLSpanElement | null>(null);
  const dimsRef = useRef(dims);
  dimsRef.current = dims;
  const onResizeRef = useRef(onResize);
  onResizeRef.current = onResize;
  const rowHeightRef = useRef(0);
  const viewportHeightRef = useRef(0);
  const visibleRowsRef = useRef(24);
  const followBottomRef = useRef(true);
  const scrollTopRef = useRef(0);
  const rafRef = useRef<number | null>(null);
  const scrollRafRef = useRef<number | null>(null);

  const refreshWindow = useCallback(() => {
    const emu = emuRef.current;
    if (!emu) return;
    const rowHeight = rowHeightRef.current || 1;
    const total = emu.lineCount();
    const visible = visibleRowsRef.current || dimsRef.current.rows;
    const count = Math.min(total, visible + OVERSCAN * 2);
    let start = 0;
    if (followBottomRef.current) {
      start = Math.max(0, total - count);
    } else {
      const scrollTop = scrollTopRef.current;
      start = Math.max(
        0,
        Math.min(total - count, Math.floor(scrollTop / rowHeight) - OVERSCAN),
      );
    }
    setSnap(emu.snapshotWindow(start, count));
  }, [emuRef]);

  const scheduleRender = useCallback(() => {
    if (rafRef.current !== null) return;
    rafRef.current = window.requestAnimationFrame(() => {
      rafRef.current = null;
      refreshWindow();
    });
  }, [refreshWindow]);

  const resetView = useCallback(() => {
    followBottomRef.current = true;
    refreshWindow();
  }, [refreshWindow]);

  const measureAndResize = useCallback(() => {
    const viewport = viewportRef.current;
    const probe = probeRef.current;
    if (!viewport || !probe) return;
    const rect = probe.getBoundingClientRect();
    const charW = rect.width / 10;
    const lineH = rect.height;
    if (charW <= 0 || lineH <= 0) return;
    rowHeightRef.current = lineH;
    viewportHeightRef.current = viewport.clientHeight;
    const nextCols = Math.max(20, Math.min(300, Math.floor((viewport.clientWidth - 24) / charW)));
    const nextRows = Math.max(
      8,
      Math.min(120, Math.floor((viewport.clientHeight - VIEWPORT_PADDING) / lineH)),
    );
    visibleRowsRef.current = nextRows;
    if (nextCols !== dimsRef.current.cols || nextRows !== dimsRef.current.rows) {
      setDims({ cols: nextCols, rows: nextRows });
      emuRef.current?.resize(nextCols, nextRows);
      onResizeRef.current(nextCols, nextRows);
    }
    refreshWindow();
  }, [emuRef, refreshWindow]);

  const onScroll = useCallback(() => {
    const viewport = viewportRef.current;
    const emu = emuRef.current;
    if (!viewport || !emu) return;
    const rowHeight = rowHeightRef.current || 1;
    const total = emu.lineCount();
    const viewportHeight = viewportHeightRef.current || viewport.clientHeight;
    scrollTopRef.current = viewport.scrollTop;
    const distance =
      total * rowHeight + VIEWPORT_PADDING - scrollTopRef.current - viewportHeight;
    followBottomRef.current = distance <= rowHeight * 1.5;
    if (scrollRafRef.current !== null) return;
    scrollRafRef.current = window.requestAnimationFrame(() => {
      scrollRafRef.current = null;
      refreshWindow();
    });
  }, [emuRef, refreshWindow]);

  useEffect(() => {
    if (!active) return;
    const viewport = viewportRef.current;
    if (!viewport || typeof ResizeObserver === "undefined") return;
    measureAndResize();
    const ro = new ResizeObserver(measureAndResize);
    ro.observe(viewport);
    return () => ro.disconnect();
  }, [active, measureAndResize]);

  useEffect(
    () => () => {
      if (rafRef.current !== null) window.cancelAnimationFrame(rafRef.current);
      if (scrollRafRef.current !== null) window.cancelAnimationFrame(scrollRafRef.current);
    },
    [],
  );

  useLayoutEffect(() => {
    if (!followBottomRef.current) return;
    const viewport = viewportRef.current;
    if (!viewport) return;
    const rowHeight = rowHeightRef.current || 1;
    const viewportHeight = viewportHeightRef.current || viewport.clientHeight;
    const bottom = Math.max(
      0,
      snap.totalLines * rowHeight + VIEWPORT_PADDING - viewportHeight,
    );
    viewport.scrollTop = bottom;
    scrollTopRef.current = bottom;
  }, [snap]);

  return {
    dims,
    dimsRef,
    snap,
    viewportRef,
    probeRef,
    rowHeightRef,
    scheduleRender,
    resetView,
    onScroll,
  };
}
