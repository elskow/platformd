import { MagnifyingGlass, X } from "@phosphor-icons/react";

import { cn } from "@/lib/utils";
import { Button } from "./button";
import { Select, SelectContent, SelectItem, SelectTrigger } from "./select";

export function SearchInput({
  value,
  onValueChange,
  placeholder,
  ariaLabel,
  clearLabel = "Clear filter",
  className,
  inputClassName,
  id,
}: {
  value: string;
  onValueChange: (next: string) => void;
  placeholder: string;
  ariaLabel?: string;
  clearLabel?: string;
  className?: string;
  inputClassName?: string;
  id?: string;
}) {
  return (
    <div className={cn("relative min-w-0 flex-1 sm:min-w-52", className)}>
      <MagnifyingGlass
        aria-hidden="true"
        className="pointer-events-none absolute left-2.5 top-1/2 size-3.5 -translate-y-1/2 text-faint"
      />
      <input
        id={id}
        type="search"
        value={value}
        onChange={(event) => onValueChange(event.target.value)}
        placeholder={placeholder}
        aria-label={ariaLabel ?? placeholder}
        className={cn(
          "h-8 w-full min-w-0 rounded-control border border-border-strong bg-surface pl-8 pr-9 text-[13px] text-fg transition-[color,background-color,border-color,box-shadow] duration-150 ease-quiet hover:border-fg-2/60 placeholder:text-faint focus-visible:border-fg focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-fg [@media(max-width:820px)]:min-h-11 [@media(max-width:820px)]:pr-11 [@media(max-width:820px)]:text-[1rem]",
          inputClassName,
        )}
      />
      {value ? (
        <button
          type="button"
          onClick={() => onValueChange("")}
          aria-label={clearLabel}
          className="absolute right-1 top-1/2 grid size-7 -translate-y-1/2 cursor-pointer place-items-center rounded-code text-faint transition-colors hover:bg-surface-2 hover:text-fg [@media(max-width:820px)]:size-10"
        >
          <X aria-hidden="true" className="size-3.5" weight="bold" />
        </button>
      ) : null}
    </div>
  );
}

export type SegmentedOption<T extends string | number | null> = {
  id: T;
  label: string;
  count?: number;
};

const NULL_SENTINEL = "__null__";

export function SegmentedFilter<T extends string | number | null>({
  options,
  value,
  onValueChange,
  ariaLabel,
  className,
  size = "default",
  stretch = false,
  mobileSelectLabel,
}: {
  options: readonly SegmentedOption<T>[];
  value: T;
  onValueChange: (next: T) => void;
  ariaLabel: string;
  className?: string;
  size?: "default" | "sm";
  stretch?: boolean;
  mobileSelectLabel?: string;
}) {
  const activeOption = options.find((opt) => opt.id === value);
  const encode = (id: T) => (id === null ? NULL_SENTINEL : String(id));

  const segmented = (
    <div
      role="group"
      aria-label={ariaLabel}
      className={cn(
        stretch ? "grid auto-cols-fr grid-flow-col" : "inline-flex",
        size === "sm" ? "h-7" : "h-8",
        "items-center rounded-control border border-border bg-surface-2/50 p-0.5",
        mobileSelectLabel && "[@media(max-width:820px)]:hidden",
        className,
      )}
    >
      {options.map((option) => {
        const active = option.id === value;
        return (
          <button
            key={String(option.id)}
            type="button"
            aria-pressed={active}
            onClick={() => onValueChange(option.id)}
            className={cn(
              "inline-flex h-full min-w-0 cursor-pointer items-center justify-center gap-1.5 whitespace-nowrap rounded-[3px] border px-2.5 text-[12px] font-medium transition-colors duration-150 ease-quiet",
              size === "sm" && "px-2 text-[11px]",
              active
                ? "border-border bg-surface text-fg"
                : "border-transparent bg-transparent text-muted hover:text-fg",
            )}
          >
            <span className="truncate">{option.label}</span>
            {typeof option.count === "number" ? (
              <span
                className={cn(
                  "shrink-0 font-mono text-[11px] tabular-nums",
                  active ? "text-fg-2" : "text-faint",
                )}
              >
                {option.count}
              </span>
            ) : null}
          </button>
        );
      })}
    </div>
  );

  if (!mobileSelectLabel) return segmented;

  return (
    <>
      {segmented}
      <div className="hidden min-w-0 [@media(max-width:820px)]:block [@media(max-width:820px)]:w-full">
        <Select
          value={encode(value)}
          onValueChange={(raw) => {
            const match = options.find((opt) => encode(opt.id) === raw);
            if (match) onValueChange(match.id);
          }}
        >
          <SelectTrigger
            aria-label={ariaLabel}
            className="w-full bg-surface text-[13px]"
          >
            <span className="flex min-w-0 items-center gap-1.5 truncate">
              <span className="shrink-0 text-faint">{mobileSelectLabel}:</span>
              <span className="truncate font-medium text-fg">{activeOption?.label ?? ""}</span>
              {typeof activeOption?.count === "number" ? (
                <span className="shrink-0 font-mono text-[11px] tabular-nums text-muted">
                  {activeOption.count}
                </span>
              ) : null}
            </span>
          </SelectTrigger>
          <SelectContent>
            {options.map((option) => (
              <SelectItem key={encode(option.id)} value={encode(option.id)}>
                <span className="flex items-center gap-2">
                  <span>{option.label}</span>
                  {typeof option.count === "number" ? (
                    <span className="font-mono text-[11px] tabular-nums text-faint">
                      {option.count}
                    </span>
                  ) : null}
                </span>
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </div>
    </>
  );
}

export function NoMatchesState({
  title,
  hint,
  onClear,
  clearLabel = "Clear filters",
  compact = false,
  className,
}: {
  title: string;
  hint: string;
  onClear?: () => void;
  clearLabel?: string;
  compact?: boolean;
  className?: string;
}) {
  return (
    <div
      className={cn(
        compact
          ? "flex w-full min-w-0 flex-col items-center justify-center rounded-card border border-dashed border-border-strong bg-bg/50 px-6 py-10 text-center"
          : "flex min-h-[22rem] w-full min-w-0 flex-1 flex-col items-center justify-center rounded-card border border-dashed border-border-strong bg-bg/50 px-6 py-12 text-center [@media(max-width:820px)]:min-h-[18rem]",
        className,
      )}
    >
      <span className="mb-3.5 grid size-11 place-items-center rounded-control border border-border bg-surface text-muted">
        <MagnifyingGlass aria-hidden="true" className="size-5" />
      </span>
      <p className="m-0 text-[15px] font-semibold tracking-[-0.015em] text-fg">{title}</p>
      <p className="mx-auto m-0 mt-1.5 max-w-[30rem] text-[13px] leading-relaxed text-muted">{hint}</p>
      {onClear ? (
        <Button type="button" variant="default" size="sm" className="mt-5" onClick={onClear}>
          <X aria-hidden="true" className="size-3" weight="bold" />
          {clearLabel}
        </Button>
      ) : null}
    </div>
  );
}
