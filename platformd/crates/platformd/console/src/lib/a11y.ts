import type * as React from "react";

/**
 * Handles ArrowLeft, ArrowRight, Home, and End keyboard navigation for ARIA tablists.
 * Moves both selection and DOM focus to the target tab button inside the tablist container.
 */
export function handleTabListKeyDown<T extends string | number>(
  event: React.KeyboardEvent<HTMLElement>,
  ids: readonly T[],
  current: T,
  onSelect: (id: T) => void,
): void {
  if (ids.length === 0) return;
  const index = ids.indexOf(current);
  let nextIndex = -1;

  if (event.key === "ArrowRight") {
    nextIndex = (index + 1) % ids.length;
  } else if (event.key === "ArrowLeft") {
    nextIndex = (index - 1 + ids.length) % ids.length;
  } else if (event.key === "Home") {
    nextIndex = 0;
  } else if (event.key === "End") {
    nextIndex = ids.length - 1;
  } else {
    return;
  }

  event.preventDefault();
  const nextId = ids[nextIndex];
  if (nextId === undefined) return;
  onSelect(nextId);

  const tabs = event.currentTarget.querySelectorAll<HTMLElement>('[role="tab"]:not([disabled])');
  tabs[nextIndex]?.focus();
}
