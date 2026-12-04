import { ArrowLeft, ArrowRight, Plus, X } from "lucide-react";

import { MemberCard } from "@/routes/member-card";
import type { MemberForm, MemberPatch } from "@/routes/member-form";
import { Button } from "@/components/ui/button";

export function StepApps({
  rows,
  active,
  maxMembers,
  profiles,
  kinds,
  healths,
  memberProblems,
  filledCount,
  onSelect,
  onRemove,
  onAdd,
  onMemberChange,
  onBack,
  onReview,
}: {
  rows: MemberForm[];
  active: number;
  maxMembers: number;
  profiles: { name: string; label: string; floor_mib: number }[];
  kinds: string[];
  healths: string[];
  memberProblems: [string, string][];
  filledCount: number;
  onSelect: (index: number) => void;
  onRemove: (index: number) => void;
  onAdd: () => void;
  onMemberChange: (index: number, patch: MemberPatch) => void;
  onBack: () => void;
  onReview: () => void;
}) {
  return (
    <section className="overflow-hidden rounded-lg border border-border bg-bg">
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2/40 px-4 py-2.5">
        <div
          className="flex min-w-0 flex-wrap items-center gap-1.5"
          role="tablist"
          aria-label="Apps in this deployment"
        >
          {rows.map((member, index) => {
            const selected = index === active;
            const named = member.name.trim().length > 0;
            const tabLabel = member.name.trim() || `app-${index + 1}`;
            return (
              <div
                key={index}
                className={`inline-flex h-7 items-center rounded-control border transition-colors duration-120 ease-quiet ${
                  selected
                    ? "border-border bg-bg text-fg"
                    : "border-transparent bg-transparent text-muted hover:bg-surface-2/70 hover:text-fg"
                }`}
              >
                <button
                  type="button"
                  role="tab"
                  aria-selected={selected}
                  onClick={() => onSelect(index)}
                  className={`inline-flex h-full cursor-pointer items-center gap-1.5 bg-transparent pl-2.5 font-mono text-[12px] text-inherit ${
                    rows.length > 1 ? "pr-1.5" : "pr-2.5"
                  } ${selected ? "font-medium" : ""}`}
                >
                  <span
                    className={`size-1.5 rounded-full ${named ? "bg-green" : "bg-faint/50"}`}
                    aria-hidden="true"
                  />
                  <span>{tabLabel}</span>
                </button>
                {rows.length > 1 ? (
                  <button
                    type="button"
                    aria-label={`Remove ${tabLabel}`}
                    onClick={() => onRemove(index)}
                    className="mr-1 grid size-4 cursor-pointer place-items-center rounded text-faint transition-colors hover:bg-surface-2 hover:text-red"
                  >
                    <X className="size-3" aria-hidden="true" />
                  </button>
                ) : null}
              </div>
            );
          })}
        </div>

        <div className="flex items-center gap-2.5">
          <span className="font-mono text-[11px] tabular-nums text-faint">
            {rows.length}/{maxMembers}
          </span>
          {rows.length < maxMembers ? (
            <Button
              type="button"
              variant="ghost"
              size="sm"
              className="h-7 gap-1 border border-border bg-bg px-2.5 text-[12px] text-fg-2 hover:text-fg"
              onClick={onAdd}
            >
              <Plus aria-hidden="true" className="size-3.5" />
              Add app
            </Button>
          ) : null}
        </div>
      </div>

      <div className="bg-bg">
        {rows.map((member, index) => (
          <MemberCard
            key={index}
            member={member}
            index={index}
            active={index === active}
            profiles={profiles}
            kinds={kinds}
            healths={healths}
            onChange={(patch) => onMemberChange(index, patch)}
          />
        ))}
      </div>

      {memberProblems.length > 0 ? (
        <div className="border-t border-border bg-surface-2/60 px-4 py-2.5" role="alert">
          <ul className="m-0 flex list-none flex-col gap-1 p-0 text-[12px] text-red">
            {memberProblems.map(([key, message]) => (
              <li key={key}>
                <span className="font-mono">{key}</span>: {message}
              </li>
            ))}
          </ul>
        </div>
      ) : null}

      <div className="flex flex-wrap items-center justify-between gap-3 border-t border-border bg-surface-2/30 px-4 py-2.5">
        <Button
          type="button"
          variant="ghost"
          size="sm"
          className="h-8 gap-1.5 text-[12px] text-muted hover:text-fg"
          onClick={onBack}
        >
          <ArrowLeft aria-hidden="true" className="size-3.5" />
          Back
        </Button>
        <Button
          type="button"
          variant="primary"
          size="sm"
          className="h-8 gap-1.5"
          disabled={filledCount === 0}
          onClick={onReview}
        >
          Review {filledCount} {filledCount === 1 ? "app" : "apps"}
          <ArrowRight aria-hidden="true" className="size-3.5" />
        </Button>
      </div>
    </section>
  );
}
