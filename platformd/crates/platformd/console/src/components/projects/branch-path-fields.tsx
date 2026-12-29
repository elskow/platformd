import { useEffect, useId, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { CaretUpDown, Check, CircleNotch, GitBranch, MagnifyingGlass } from "@phosphor-icons/react";

import { FieldError, Hint } from "@/components/field";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { useAnchoredPopup } from "./anchored-popup";

interface BranchPathFieldsProps {
  branches: readonly string[];
  branch: string;
  onBranchChange: (value: string) => void;
  disabled?: boolean;
  loading: boolean;
  error: string | null;
  path: string;
  onPathChange: (value: string) => void;
  fieldErrors: Record<string, string>;
}

export function BranchPathFields({
  branches,
  branch,
  onBranchChange,
  disabled = false,
  loading,
  error,
  path,
  onPathChange,
  fieldErrors,
}: BranchPathFieldsProps) {
  const [open, setOpen] = useState(false);
  const [branchFilter, setBranchFilter] = useState("");
  const [highlightIndex, setHighlightIndex] = useState(0);

  const triggerRef = useRef<HTMLButtonElement | null>(null);
  const popupRef = useRef<HTMLDivElement | null>(null);
  const searchRef = useRef<HTMLInputElement | null>(null);
  const listRef = useRef<HTMLUListElement | null>(null);
  const listboxId = useId();
  const labelId = useId();

  const popupPos = useAnchoredPopup(open, triggerRef);

  const filteredBranches = branchFilter.trim()
    ? branches.filter((b) => b.toLowerCase().includes(branchFilter.trim().toLowerCase()))
    : branches;

  useEffect(() => {
    if (!open) return;
    setHighlightIndex(0);
    const frame = requestAnimationFrame(() => {
      searchRef.current?.focus();
    });
    return () => cancelAnimationFrame(frame);
  }, [open]);

  useEffect(() => {
    setHighlightIndex(0);
  }, [branchFilter]);

  useEffect(() => {
    if (!open) return;
    const handlePointerDown = (event: MouseEvent) => {
      const target = event.target as Node;
      if (triggerRef.current?.contains(target) || popupRef.current?.contains(target)) {
        return;
      }
      setOpen(false);
    };
    document.addEventListener("mousedown", handlePointerDown);
    return () => document.removeEventListener("mousedown", handlePointerDown);
  }, [open]);

  useEffect(() => {
    if (!open || !listRef.current) return;
    const activeEl = listRef.current.children[highlightIndex] as HTMLElement | undefined;
    activeEl?.scrollIntoView({ block: "nearest" });
  }, [highlightIndex, open]);

  const selectBranch = (name: string) => {
    onBranchChange(name);
    setBranchFilter("");
    setOpen(false);
    triggerRef.current?.focus();
  };

  const handleKeyDown = (event: React.KeyboardEvent) => {
    if (!open) {
      if (event.key === "ArrowDown" || event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        setOpen(true);
      }
      return;
    }

    if (event.key === "Escape") {
      event.preventDefault();
      setOpen(false);
      triggerRef.current?.focus();
    } else if (event.key === "ArrowDown") {
      event.preventDefault();
      setHighlightIndex((prev) => (filteredBranches.length === 0 ? 0 : (prev + 1) % filteredBranches.length));
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      setHighlightIndex((prev) =>
        filteredBranches.length === 0 ? 0 : (prev - 1 + filteredBranches.length) % filteredBranches.length,
      );
    } else if (event.key === "Enter" && filteredBranches[highlightIndex]) {
      event.preventDefault();
      selectBranch(filteredBranches[highlightIndex]);
    }
  };

  const activeOptionId = open && filteredBranches[highlightIndex] ? `${listboxId}-option-${highlightIndex}` : undefined;

  return (
    <div className="grid grid-cols-1 gap-x-5 gap-y-4 sm:grid-cols-2">
      {/* Branch Combobox */}
      <div className="flex flex-col gap-1.5">
        <div className="flex h-5 items-center justify-between gap-2">
          <Label id={labelId}>Branch</Label>
          {loading ? (
            <span className="inline-flex items-center gap-1 text-[11px] text-muted">
              <CircleNotch aria-hidden="true" className="size-3 motion-safe:animate-spin" />
              Fetching…
            </span>
          ) : !disabled && branches.length > 0 ? (
            <span className="font-mono text-[11px] text-muted">
              {branches.length} {branches.length === 1 ? "branch" : "branches"}
            </span>
          ) : null}
        </div>

        {error ? (
          <FieldError>{error}</FieldError>
        ) : (
          <button
            ref={triggerRef}
            type="button"
            role="combobox"
            aria-labelledby={labelId}
            aria-expanded={open}
            aria-haspopup="listbox"
            aria-controls={listboxId}
            aria-owns={open ? listboxId : undefined}
            aria-activedescendant={activeOptionId}
            aria-invalid={fieldErrors.branch ? true : undefined}
            disabled={disabled || loading}
            onClick={() => setOpen((prev) => !prev)}
            onKeyDown={handleKeyDown}
            className={`flex h-9.5 w-full items-center justify-between gap-2 rounded-control border bg-bg px-3 text-left text-[13px] transition-colors focus:outline-none disabled:cursor-not-allowed disabled:bg-surface-2/40 disabled:text-muted ${
              fieldErrors.branch
                ? "border-red"
                : open
                  ? "border-border-strong ring-2 ring-fg/10"
                  : "border-border-strong/70 hover:border-border-strong"
            }`}
          >
            <span className="flex min-w-0 items-center gap-2">
              <GitBranch aria-hidden="true" className="size-3.5 shrink-0 text-muted" />
              {branch ? (
                <span className="truncate font-mono text-[12.5px] font-medium text-fg">{branch}</span>
              ) : (
                <span className="truncate text-muted">
                  {disabled ? "Select a repository first" : loading ? "Loading branches…" : "Select a branch…"}
                </span>
              )}
            </span>

            <CaretUpDown aria-hidden="true" className="size-4 shrink-0 text-muted" />
          </button>
        )}

        {fieldErrors.branch ? (
          <FieldError>{fieldErrors.branch}</FieldError>
        ) : (
          <Hint>The branch head evaluated during sync.</Hint>
        )}

        {/* Portaled Branch Dropdown */}
        {open && popupPos && typeof document !== "undefined"
          ? createPortal(
              <div
                ref={popupRef}
                onKeyDown={handleKeyDown}
                style={{
                  position: "fixed",
                  left: popupPos.left,
                  width: popupPos.width,
                  top: popupPos.top,
                  bottom: popupPos.bottom,
                }}
                className="z-50 overflow-hidden rounded-card border border-border-strong bg-surface shadow-pop"
              >
                {branches.length > 5 ? (
                  <div className="flex items-center gap-2 border-b border-border bg-surface-2/50 px-3 py-2">
                    <MagnifyingGlass aria-hidden="true" className="size-3.5 shrink-0 text-muted" />
                    <input
                      ref={searchRef}
                      type="text"
                      value={branchFilter}
                      aria-label="Filter branches"
                      placeholder="Filter branches…"
                      onChange={(event) => setBranchFilter(event.target.value)}
                      className="min-w-0 flex-1 bg-transparent font-mono text-[12px] text-fg placeholder:font-sans placeholder:text-muted focus:outline-none"
                    />
                  </div>
                ) : null}

                {filteredBranches.length === 0 ? (
                  <div className="px-3.5 py-5 text-center text-[12px] text-muted">
                    No branches matching &ldquo;{branchFilter.trim()}&rdquo;.
                  </div>
                ) : (
                  <ul
                    ref={listRef}
                    id={listboxId}
                    role="listbox"
                    aria-labelledby={labelId}
                    className="m-0 max-h-56 list-none overflow-y-auto p-1"
                  >
                    {filteredBranches.map((item, idx) => {
                      const isSelected = item === branch;
                      const isHighlighted = idx === highlightIndex;

                      return (
                        <li
                          key={item}
                          id={`${listboxId}-option-${idx}`}
                          role="option"
                          aria-selected={isSelected}
                          onMouseEnter={() => setHighlightIndex(idx)}
                          onClick={() => selectBranch(item)}
                          className={`flex cursor-pointer items-center justify-between gap-2 rounded-md px-3 py-2 font-mono text-[12.5px] transition-colors ${
                            isHighlighted ? "bg-surface-2 text-fg" : "text-fg-2"
                          }`}
                        >
                          <span className="flex min-w-0 items-center gap-2">
                            <GitBranch aria-hidden="true" className="size-3.5 shrink-0 text-muted" />
                            <span className={`truncate ${isSelected ? "font-semibold text-fg" : ""}`}>{item}</span>
                          </span>
                          {isSelected ? <Check aria-hidden="true" className="size-3.5 shrink-0 text-green" /> : null}
                        </li>
                      );
                    })}
                  </ul>
                )}
              </div>,
              document.body,
            )
          : null}
      </div>

      {/* Relative Subdirectory Path */}
      <div className="flex flex-col gap-1.5">
        <div className="flex h-5 items-center justify-between gap-2">
          <Label htmlFor="project-flake-path">Path</Label>
          <span className="font-mono text-[11px] text-muted">Optional</span>
        </div>

        <Input
          id="project-flake-path"
          value={path}
          disabled={disabled}
          autoComplete="off"
          spellCheck={false}
          placeholder="deploy"
          aria-invalid={fieldErrors.path ? true : undefined}
          onChange={(event) => onPathChange(event.target.value)}
          className="h-9.5 bg-bg font-mono text-[12.5px] disabled:bg-surface-2/40 aria-[invalid=true]:border-red"
        />

        {fieldErrors.path ? (
          <FieldError>{fieldErrors.path}</FieldError>
        ) : (
          <Hint>Relative to the repository root. Leave empty for root.</Hint>
        )}
      </div>
    </div>
  );
}
