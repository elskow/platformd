import { useCallback, useEffect, useLayoutEffect, useState } from "react";

interface PopupPosition {
  left: number;
  width: number;
  top?: number;
  bottom?: number;
}

export function useAnchoredPopup(
  open: boolean,
  triggerRef: React.RefObject<HTMLElement | null>,
  popupRef?: React.RefObject<HTMLElement | null>,
) {
  const [pos, setPos] = useState<PopupPosition | null>(null);

  const updatePosition = useCallback(() => {
    const el = triggerRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const spaceBelow = window.innerHeight - rect.bottom;
    const openAbove = spaceBelow < 260 && rect.top > 280;

    const next: PopupPosition = openAbove
      ? { left: rect.left, width: rect.width, bottom: window.innerHeight - rect.top + 6 }
      : { left: rect.left, width: rect.width, top: rect.bottom + 6 };

    setPos((prev) =>
      prev &&
      prev.left === next.left &&
      prev.width === next.width &&
      prev.top === next.top &&
      prev.bottom === next.bottom
        ? prev
        : next,
    );
  }, [triggerRef]);

  useLayoutEffect(() => {
    if (!open) {
      setPos(null);
      return;
    }
    updatePosition();
  }, [open, updatePosition]);

  useEffect(() => {
    if (!open) return;
    const onScroll = (event: Event) => {
      const target = event.target;
      if (target instanceof Node && popupRef?.current?.contains(target)) {
        return;
      }
      updatePosition();
    };
    window.addEventListener("scroll", onScroll, true);
    window.addEventListener("resize", updatePosition);
    return () => {
      window.removeEventListener("scroll", onScroll, true);
      window.removeEventListener("resize", updatePosition);
    };
  }, [open, popupRef, updatePosition]);

  return pos;
}

