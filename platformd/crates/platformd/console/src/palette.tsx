import { useNavigate } from "@tanstack/react-router";
import { useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { MagnifyingGlass } from "@phosphor-icons/react";

import { usePalette } from "./api/hooks";
import type { PaletteRow } from "./api/client";
import { Tooltip } from "@/components/ui/tooltip";
import { cn } from "@/lib/utils";

export function CommandPalette({
  compact = false,
  enableShortcut = true,
  className,
}: {
  compact?: boolean;
  enableShortcut?: boolean;
  className?: string;
}) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [debouncedQuery, setDebouncedQuery] = useState("");
  const [active, setActive] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  const dialogRef = useRef<HTMLDivElement>(null);
  const previousFocusRef = useRef<HTMLElement | null>(null);
  const wasOpenRef = useRef(false);

  useEffect(() => {
    if (!open) {
      setDebouncedQuery("");
      return;
    }
    const timer = window.setTimeout(() => setDebouncedQuery(query), 120);
    return () => window.clearTimeout(timer);
  }, [open, query]);

  const results = usePalette(debouncedQuery, open);
  const rows: PaletteRow[] = useMemo(() => (open ? (results.data?.rows ?? []) : []), [open, results.data]);
  const isMac =
    typeof navigator !== "undefined" && /Mac|iPhone|iPad|iPod/i.test(navigator.platform || navigator.userAgent);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (enableShortcut && (event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        setOpen((was) => !was);
        return;
      }
      if (open && event.key === "Escape") setOpen(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [enableShortcut, open]);

  useEffect(() => {
    if (open) {
      if (!wasOpenRef.current) {
        previousFocusRef.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
      }
      wasOpenRef.current = true;
      setQuery("");
      setActive(0);
      input.current?.focus();
    } else if (wasOpenRef.current) {
      wasOpenRef.current = false;
      previousFocusRef.current?.focus();
      previousFocusRef.current = null;
    }
  }, [open]);

  const handleDialogKeyDown = (event: React.KeyboardEvent<HTMLDivElement>) => {
    if (event.key !== "Tab") return;
    const container = dialogRef.current;
    if (!container) return;
    const focusable = Array.from(
      container.querySelectorAll<HTMLElement>(
        'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
      ),
    );
    if (focusable.length === 0) return;
    const first = focusable[0]!;
    const last = focusable[focusable.length - 1]!;
    if (event.shiftKey) {
      if (document.activeElement === first || !container.contains(document.activeElement)) {
        event.preventDefault();
        last.focus();
      }
    } else if (document.activeElement === last || !container.contains(document.activeElement)) {
      event.preventDefault();
      first.focus();
    }
  };

  useEffect(() => setActive(0), [results.data]);

  const navigate = useNavigate();
  const go = (row: PaletteRow | undefined) => {
    if (!row) return;
    setOpen(false);
    void navigate({ href: row.url });
  };

  const onKeyDown = (event: React.KeyboardEvent) => {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      setActive((at) => Math.min(at + 1, Math.max(rows.length - 1, 0)));
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      setActive((at) => Math.max(at - 1, 0));
    } else if (event.key === "Enter") {
      event.preventDefault();
      go(rows[active]);
    }
  };

  return (
    <>
      {compact ? (
        <Tooltip content={isMac ? "Search (⌘K)" : "Search (Ctrl+K)"} side="bottom">
          <button
            type="button"
            className={cn(
              "grid size-7 shrink-0 cursor-pointer place-items-center border border-border bg-surface text-muted transition-colors duration-150 ease-quiet hover:border-border-strong hover:text-fg",
              !className?.includes("rounded-") && "rounded-full",
              className,
            )}
            aria-label="Search pages and apps"
            onClick={() => setOpen(true)}
          >
            <MagnifyingGlass aria-hidden="true" className="size-3.5" />
          </button>
        </Tooltip>
      ) : (
        <button
          type="button"
          className={cn(
            "flex h-11 w-full cursor-pointer items-center justify-between gap-2 rounded-control border border-border bg-surface px-3 text-[13px] text-muted transition-colors duration-150 ease-quiet hover:border-border-strong hover:text-fg",
            className,
          )}
          aria-label="Search pages and apps"
          onClick={() => setOpen(true)}
        >
          <span className="flex items-center gap-2">
            <MagnifyingGlass aria-hidden="true" className="size-4 shrink-0" />
            Search
          </span>
          <kbd className="rounded-code border border-border bg-surface-2 px-1.5 py-0.5 font-mono text-[11px] text-muted [@media(max-width:820px)]:hidden">
            {isMac ? "⌘K" : "Ctrl K"}
          </kbd>
        </button>
      )}

      {open
        ? createPortal(
            <div
              className="fixed inset-0 z-[70] grid items-start justify-items-center bg-scrim px-4 pt-24"
              role="presentation"
              onClick={() => setOpen(false)}
            >
              <div
                ref={dialogRef}
                className="w-[min(34rem,100%)] overflow-hidden rounded-card border border-border-strong bg-surface shadow-pop"
                role="dialog"
                aria-modal="true"
                aria-label="Command palette"
                onKeyDown={handleDialogKeyDown}
                onClick={(event) => event.stopPropagation()}
              >
                <input
                  ref={input}
                  role="combobox"
                  aria-autocomplete="list"
                  aria-expanded={open}
                  aria-haspopup="listbox"
                  className="w-full border-0 border-b border-border bg-transparent px-4 py-3 text-[13px] text-fg placeholder:text-faint focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-fg [@media(max-width:820px)]:text-[1rem]"
                  placeholder="Search pages and apps…"
                  value={query}
                  onChange={(event) => setQuery(event.target.value)}
                  onKeyDown={onKeyDown}
                  aria-controls="palette-list"
                  aria-activedescendant={rows[active] ? `palette-row-${active}` : undefined}
                />
                <ul id="palette-list" className="m-0 max-h-[44vh] list-none overflow-y-auto p-1.5" role="listbox">
                  {rows.map((row, index) => (
                    <li key={`${row.url}-${row.label}`}>
                      <button
                        type="button"
                        id={`palette-row-${index}`}
                        role="option"
                        aria-selected={index === active}
                        className="flex w-full cursor-pointer items-center justify-between gap-4 rounded-code border-0 bg-transparent px-2.5 py-2 text-left text-[13px] text-fg transition-colors duration-150 ease-quiet aria-selected:bg-surface-2 [@media(max-width:820px)]:min-h-11"
                        onMouseEnter={() => setActive(index)}
                        onClick={() => go(row)}
                      >
                        <span>{row.label}</span>
                        <span className="font-mono text-[11px] text-muted">{row.hint}</span>
                      </button>
                    </li>
                  ))}
                  {rows.length === 0 && !results.isPending ? (
                    <li className="px-2.5 py-3 text-[12px] text-muted">Nothing matches “{query}”.</li>
                  ) : null}
                </ul>
              </div>
            </div>,
            document.body,
          )
        : null}
    </>
  );
}
