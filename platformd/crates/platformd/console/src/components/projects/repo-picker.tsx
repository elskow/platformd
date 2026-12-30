import { useEffect, useId, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { ArrowCounterClockwise, CaretUpDown, Check, FolderSimple, GitBranch, MagnifyingGlass, X } from "@phosphor-icons/react";

import { FieldError, Hint } from "@/components/field";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { Skeleton } from "@/components/ui/skeleton";
import { useAnchoredPopup } from "./anchored-popup";
import type { RepoOption } from "./source-options";

interface RepoPickerProps {
  repos: readonly RepoOption[];
  filtered: readonly RepoOption[];
  filter: string;
  onFilterChange: (value: string) => void;
  value: string;
  onChange: (fullName: string) => void;
  loading: boolean;
  error: string | null;
  loaded: boolean;
  fieldError?: string;
}

function splitRepoName(fullName: string): { owner: string; name: string } {
  const slash = fullName.indexOf("/");
  if (slash === -1) return { owner: "", name: fullName };
  return { owner: fullName.slice(0, slash + 1), name: fullName.slice(slash + 1) };
}

export function RepoPicker({
  repos,
  filtered,
  filter,
  onFilterChange,
  value,
  onChange,
  loading,
  error,
  loaded,
  fieldError,
}: RepoPickerProps) {
  const [open, setOpen] = useState(false);
  const [highlightIndex, setHighlightIndex] = useState(0);

  const triggerRef = useRef<HTMLButtonElement | null>(null);
  const popupRef = useRef<HTMLDivElement | null>(null);
  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const listRef = useRef<HTMLUListElement | null>(null);
  const listboxId = useId();
  const labelId = useId();

  const popupPos = useAnchoredPopup(open, triggerRef, popupRef);
  const selectedRepo = repos.find((r) => r.full_name === value) ?? null;

  useEffect(() => {
    if (!open) return;
    setHighlightIndex(0);
    const frame = requestAnimationFrame(() => {
      searchInputRef.current?.focus();
    });
    return () => cancelAnimationFrame(frame);
  }, [open]);

  useEffect(() => {
    setHighlightIndex(0);
  }, [filter]);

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

  if (loading) {
    return (
      <div className="flex flex-col gap-1.5">
        <Skeleton className="h-5 w-28" />
        <Skeleton className="h-9.5 w-full" />
      </div>
    );
  }

  if (error) {
    return <FieldError>{error}</FieldError>;
  }

  const selectRepo = (fullName: string) => {
    onChange(fullName);
    onFilterChange("");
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
      setHighlightIndex((prev) => (filtered.length === 0 ? 0 : (prev + 1) % filtered.length));
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      setHighlightIndex((prev) => (filtered.length === 0 ? 0 : (prev - 1 + filtered.length) % filtered.length));
    } else if (event.key === "Enter" && filtered[highlightIndex]) {
      event.preventDefault();
      selectRepo(filtered[highlightIndex].full_name);
    }
  };

  const parsedSelected = value ? splitRepoName(value) : null;
  const activeOptionId = open && filtered[highlightIndex] ? `${listboxId}-option-${highlightIndex}` : undefined;
  const showQuickPicks = loaded && repos.length > 0 && repos.length <= 6;

  return (
    <div className="flex flex-col gap-2">
      <div className="flex h-5 items-center justify-between gap-2">
        <Label id={labelId}>Repository</Label>
        {loaded ? (
          <span className="font-mono text-[11px] text-muted">
            {repos.length} {repos.length === 1 ? "repository" : "repositories"}
          </span>
        ) : null}
      </div>

      {/* Trigger anchored directly to the portaled dropdown */}
      <div className="flex min-w-0 items-center gap-1">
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
          aria-invalid={fieldError ? true : undefined}
          onClick={() => setOpen((prev) => !prev)}
          onKeyDown={handleKeyDown}
          className={`flex h-9.5 min-w-0 flex-1 items-center justify-between gap-2 rounded-control border bg-bg px-3 text-left text-[13px] transition-colors focus:outline-none ${
            fieldError
              ? "border-red"
              : open
                ? "border-border-strong ring-2 ring-fg/10"
                : "border-border-strong/70 hover:border-border-strong"
          }`}
        >
          <span className="flex min-w-0 items-center gap-2.5">
            <FolderSimple aria-hidden="true" className="size-4 shrink-0 text-muted" />
            {parsedSelected ? (
              <span className="truncate font-mono text-[13px]">
                <span className="text-muted">{parsedSelected.owner}</span>
                <span className="font-semibold text-fg">{parsedSelected.name}</span>
              </span>
            ) : (
              <span className="truncate text-muted">
                {loaded && repos.length === 0 ? "No repositories found for this installation" : "Select a repository…"}
              </span>
            )}
          </span>

          <span className="flex shrink-0 items-center gap-2">
            {selectedRepo?.default_branch ? (
              <span className="hidden items-center gap-1 rounded-control border border-border bg-surface-2 px-1.5 py-0.5 font-mono text-[11px] text-fg-2 sm:inline-flex">
                <GitBranch aria-hidden="true" className="size-2.5 text-muted" />
                {selectedRepo.default_branch}
              </span>
            ) : null}

            <CaretUpDown aria-hidden="true" className="size-4 text-muted" />
          </span>
        </button>

        {value ? (
          <button
            type="button"
            aria-label="Clear selected repository"
            onClick={() => {
              onChange("");
              onFilterChange("");
              triggerRef.current?.focus();
            }}
            className="grid size-9.5 shrink-0 place-items-center rounded-control border border-border-strong/70 bg-bg text-muted transition-colors hover:border-border-strong hover:bg-surface-2 hover:text-fg"
          >
            <X aria-hidden="true" className="size-3.5" />
          </button>
        ) : null}
      </div>

      {/* 1-Click Quick Picks when installation has <= 6 repositories */}
      {showQuickPicks ? (
        <div className="flex flex-wrap items-center gap-1.5 pt-0.5">
          <span className="text-[11px] text-muted">Quick pick:</span>
          {repos.map((item) => {
            const isSelected = item.full_name === value;
            const { name } = splitRepoName(item.full_name);
            return (
              <button
                key={item.full_name}
                type="button"
                onClick={() => selectRepo(item.full_name)}
                className={`inline-flex h-6 items-center gap-1.5 rounded-control border px-2 font-mono text-[11px] transition-colors ${
                  isSelected
                    ? "border-border-strong bg-surface-2 font-semibold text-fg"
                    : "border-border bg-surface-2/50 text-fg-2 hover:border-border-strong hover:bg-surface-2 hover:text-fg"
                }`}
              >
                {isSelected ? <Check aria-hidden="true" className="size-3 text-green" /> : null}
                <span>{name}</span>
              </button>
            );
          })}
        </div>
      ) : null}

      {fieldError ? (
        <FieldError>{fieldError}</FieldError>
      ) : (
        <Hint>
          Select the repository containing <code className="font-mono text-fg-2">flake.nix</code>.
        </Hint>
      )}

      {/* Portaled Dropdown Panel */}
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
              {/* MagnifyingGlass Header */}
              <div className="flex items-center gap-2 border-b border-border bg-surface-2/50 px-3 py-2.5">
                <MagnifyingGlass aria-hidden="true" className="size-3.5 shrink-0 text-muted" />
                <input
                  ref={searchInputRef}
                  type="text"
                  value={filter}
                  aria-label="Filter repositories"
                  placeholder="Type to filter by owner or repository name…"
                  onChange={(event) => onFilterChange(event.target.value)}
                  className="min-w-0 flex-1 bg-transparent text-[13px] text-fg placeholder:text-muted focus:outline-none"
                />
                {filter ? (
                  <button
                    type="button"
                    onClick={() => {
                      onFilterChange("");
                      searchInputRef.current?.focus();
                    }}
                    className="inline-flex h-5.5 items-center gap-1 rounded-control border border-border bg-surface px-1.5 text-[11px] font-medium text-fg-2 transition-colors hover:border-border-strong hover:text-fg"
                  >
                    <X aria-hidden="true" className="size-3" />
                    <span>Clear</span>
                  </button>
                ) : null}
                <span className="shrink-0 rounded-control bg-surface px-1.5 py-0.5 font-mono text-[11px] text-muted">
                  {filtered.length} of {repos.length}
                </span>
              </div>

              {/* Options or Empty State */}
              {filtered.length === 0 ? (
                <div className="flex flex-col items-center justify-center gap-2 px-4 py-7 text-center">
                  <div className="grid size-9 place-items-center rounded-full border border-border bg-surface-2 text-muted">
                    <FolderSimple aria-hidden="true" className="size-4" />
                  </div>
                  <div>
                    <p className="m-0 text-[13px] font-medium text-fg">
                      {repos.length === 0 ? "No repositories accessible" : `No repositories match "${filter.trim()}"`}
                    </p>
                    <p className="m-0 mt-0.5 text-[12px] text-muted">
                      {repos.length === 0
                        ? "Grant this GitHub App access to at least one repository on GitHub."
                        : "Check the spelling or clear the search filter to see all repositories."}
                    </p>
                  </div>
                  {filter ? (
                    <Button
                      type="button"
                      variant="default"
                      size="sm"
                      className="mt-1"
                      onClick={() => {
                        onFilterChange("");
                        searchInputRef.current?.focus();
                      }}
                    >
                      <ArrowCounterClockwise aria-hidden="true" />
                      Reset filter
                    </Button>
                  ) : null}
                </div>
              ) : (
                <ul
                  ref={listRef}
                  id={listboxId}
                  role="listbox"
                  aria-labelledby={labelId}
                  className="m-0 max-h-64 list-none divide-y divide-border/50 overflow-y-auto p-1"
                >
                  {filtered.map((item, idx) => {
                    const isSelected = item.full_name === value;
                    const isHighlighted = idx === highlightIndex;
                    const { owner, name } = splitRepoName(item.full_name);

                    return (
                      <li
                        key={item.full_name}
                        id={`${listboxId}-option-${idx}`}
                        role="option"
                        aria-selected={isSelected}
                        onMouseEnter={() => setHighlightIndex(idx)}
                        onClick={() => selectRepo(item.full_name)}
                        className={`flex cursor-pointer items-center justify-between gap-3 rounded-control px-3 py-2 text-[13px] transition-colors ${
                          isHighlighted ? "bg-surface-2 text-fg" : "text-fg-2"
                        }`}
                      >
                        <div className="flex min-w-0 items-center gap-2.5">
                          <FolderSimple
                            aria-hidden="true"
                            className={`size-3.5 shrink-0 ${isSelected ? "text-fg" : "text-muted"}`}
                          />
                          <span className="truncate font-mono">
                            <span className="text-muted">{owner}</span>
                            <span className={isSelected ? "font-semibold text-fg" : "font-medium text-fg"}>{name}</span>
                          </span>
                        </div>

                        <div className="flex shrink-0 items-center gap-2">
                          {item.private !== undefined ? (
                            <span className="rounded-control border border-border bg-surface px-1.5 py-0.5 text-[11px] text-fg-2">
                              {item.private ? "Private" : "Public"}
                            </span>
                          ) : null}

                          {item.default_branch ? (
                            <span className="hidden items-center gap-1 rounded-control border border-border bg-surface px-1.5 py-0.5 font-mono text-[11px] text-muted sm:inline-flex">
                              <GitBranch aria-hidden="true" className="size-2.5" />
                              {item.default_branch}
                            </span>
                          ) : null}

                          <span className="grid size-4 place-items-center">
                            {isSelected ? <Check aria-hidden="true" className="size-3.5 text-green" /> : null}
                          </span>
                        </div>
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
  );
}

