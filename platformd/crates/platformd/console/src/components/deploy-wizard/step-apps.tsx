import { lazy, Suspense } from "react";
import { ArrowLeft, ArrowRight, CircleNotch, FileCode, ListBullets, Plus, X } from "@phosphor-icons/react";

import type { ImportNotice } from "@/api/client";
import { ImportSummary } from "@/components/deploy-wizard/import-summary";
import { Skeleton } from "@/components/ui/skeleton";
import { MemberCard } from "@/routes/member-card";
import type { MemberForm, MemberPatch } from "@/routes/member-form";
import { Button } from "@/components/ui/button";
import { handleTabListKeyDown } from "@/lib/a11y";

const ComposeEditor = lazy(() =>
  import("@/components/deploy-wizard/compose-editor").then((m) => ({ default: m.ComposeEditor })),
);

export function StepApps({
  mode,
  deployment,
  rows,
  active,
  dnsSuffix,
  maxMembers,
  kinds,
  composeYaml,
  composeErrors,
  composeBusy,
  importBanner,
  linkCandidatesFor,
  errorsByIndex,
  memberProblems,
  filledCount,
  onModeChange,
  onComposeChange,
  onDismissBanner,
  onSelect,
  onRemove,
  onAdd,
  onMemberChange,
  onBack,
  onReview,
}: {
  mode: "form" | "compose";
  deployment: string;
  rows: MemberForm[];
  active: number;
  dnsSuffix: string;
  maxMembers: number;
  kinds: string[];
  composeYaml: string;
  composeErrors: ImportNotice[];
  composeBusy: boolean;
  importBanner: { count: number; warnings: ImportNotice[] } | null;
  linkCandidatesFor: (index: number) => string[];
  errorsByIndex: Record<number, Record<string, string>>;
  memberProblems: [string, string][];
  filledCount: number;
  onModeChange: (next: "form" | "compose") => void;
  onComposeChange: (yaml: string) => void;
  onDismissBanner: () => void;
  onSelect: (index: number) => void;
  onRemove: (index: number) => void;
  onAdd: () => void;
  onMemberChange: (index: number, patch: MemberPatch) => void;
  onBack: () => void;
  onReview: () => void;
}) {
  return (
    <section className="overflow-hidden rounded-card border border-border bg-surface">
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2/50 px-4 py-2.5">
        <div className="flex min-w-0 flex-wrap items-center gap-2">
          <div
            role="group"
            aria-label="Configuration mode"
            className="inline-flex h-8 items-center rounded-control border border-border bg-bg p-0.5"
          >
            <button
              type="button"
              aria-pressed={mode === "form"}
              onClick={() => onModeChange("form")}
              className={`inline-flex h-full cursor-pointer items-center gap-1.5 rounded-[4px] px-2.5 text-[12px] font-medium transition-colors ${
                mode === "form"
                  ? "bg-surface-2 text-fg"
                  : "bg-transparent text-muted hover:text-fg"
              }`}
            >
              <ListBullets className="size-3.5" aria-hidden="true" />
              Form
            </button>
            <button
              type="button"
              aria-pressed={mode === "compose"}
              onClick={() => onModeChange("compose")}
              className={`inline-flex h-full cursor-pointer items-center gap-1.5 rounded-[4px] px-2.5 text-[12px] font-medium transition-colors ${
                mode === "compose"
                  ? "bg-surface-2 text-fg"
                  : "bg-transparent text-muted hover:text-fg"
              }`}
            >
              <FileCode className="size-3.5" aria-hidden="true" />
              Docker Compose
            </button>
          </div>

          {mode === "form" ? (
            <div
              className="flex min-w-0 flex-wrap items-center gap-1.5"
              role="tablist"
              aria-label="Apps in this deployment"
              onKeyDown={(event) =>
                handleTabListKeyDown(
                  event,
                  rows.map((_, i) => i),
                  active,
                  onSelect,
                )
              }
            >
              {rows.map((member, index) => {
                const selected = index === active;
                const named = member.name.trim().length > 0;
                const hasErrors = Object.keys(errorsByIndex[index] ?? {}).length > 0;
                const tabLabel = member.name.trim() || `app-${index + 1}`;
                return (
                  <div
                    key={index}
                    className={`inline-flex h-8 items-center rounded-control border transition-colors duration-120 ease-quiet ${
                      selected
                        ? "border-border bg-bg text-fg"
                        : "border-transparent bg-transparent text-muted hover:bg-surface-2/50 hover:text-fg"
                    }`}
                  >
                    <button
                      type="button"
                      role="tab"
                      aria-selected={selected}
                      tabIndex={selected ? 0 : -1}
                      onClick={() => onSelect(index)}
                      className={`inline-flex h-full cursor-pointer items-center gap-1.5 bg-transparent pl-2.5 font-mono text-[12px] text-inherit ${
                        rows.length > 1 ? "pr-1.5" : "pr-2.5"
                      } ${selected ? "font-medium" : ""}`}
                    >
                      <span
                        className={`size-2 rounded-full ${
                          hasErrors ? "bg-red" : named ? "bg-green" : "bg-faint/50"
                        }`}
                        aria-hidden="true"
                      />
                      <span>{tabLabel}</span>
                    </button>
                    {rows.length > 1 ? (
                      <button
                        type="button"
                        aria-label={`Remove ${tabLabel}`}
                        onClick={() => onRemove(index)}
                        className="mr-1 grid size-5 cursor-pointer place-items-center rounded-code text-faint transition-colors hover:bg-surface-2 hover:text-red"
                      >
                        <X className="size-3.5" aria-hidden="true" />
                      </button>
                    ) : null}
                  </div>
                );
              })}
            </div>
          ) : null}
        </div>

        {mode === "form" ? (
          <div className="flex items-center gap-2.5">
            <span className="font-mono text-[12px] tabular-nums text-faint">
              {rows.length}/{maxMembers}
            </span>
            {rows.length < maxMembers ? (
              <Button
                type="button"
                variant="ghost"
                size="sm"
                className="h-8 gap-1 border border-border bg-bg px-2.5 text-[12px] text-fg-2 hover:text-fg"
                onClick={onAdd}
              >
                <Plus aria-hidden="true" className="size-3.5" />
                Add app
              </Button>
            ) : null}
          </div>
        ) : (
          <span className="font-mono text-[12px] text-faint">
            Paste Compose YAML · max {maxMembers} services
          </span>
        )}
      </div>

      {mode === "form" && importBanner ? (
        <ImportSummary
          count={importBanner.count}
          warnings={importBanner.warnings}
          onDismiss={onDismissBanner}
        />
      ) : null}

      {mode === "compose" ? (
        <Suspense
          fallback={
            <div className="flex min-h-[20rem] flex-col gap-3 p-4">
              <Skeleton className="h-8 w-full" />
              <Skeleton className="h-64 w-full" />
            </div>
          }
        >
          <ComposeEditor
            value={composeYaml}
            deployment={deployment}
            dnsSuffix={dnsSuffix}
            errors={composeErrors}
            onChange={onComposeChange}
          />
        </Suspense>
      ) : (
        <div className="bg-bg">
          {rows.map((member, index) => (
            <MemberCard
              key={member._id ?? index}
              member={member}
              index={index}
              active={index === active}
              dnsSuffix={dnsSuffix}
              kinds={kinds}
              linkCandidates={linkCandidatesFor(index)}
              errors={errorsByIndex[index] ?? {}}
              onChange={(patch) => onMemberChange(index, patch)}
            />
          ))}
        </div>
      )}

      {mode === "form" && memberProblems.length > 0 ? (
        <div className="border-t border-border bg-surface-2/50 px-4 py-2.5" role="alert">
          <ul className="m-0 flex list-none flex-col gap-1 p-0 text-[12px] text-red">
            {memberProblems.map(([key, message]) => (
              <li key={key}>{message}</li>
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

        {mode === "compose" ? (
          <div className="flex items-center gap-2">
            <Button
              type="button"
              variant="default"
              size="sm"
              className="h-8 gap-1.5"
              disabled={!composeYaml.trim() || composeBusy}
              onClick={() => onModeChange("form")}
            >
              {composeBusy ? <CircleNotch aria-hidden="true" className="size-3.5 motion-safe:animate-spin" /> : null}
              Preview in Form
            </Button>
            <Button
              type="button"
              variant="primary"
              size="sm"
              className="h-8 gap-1.5"
              disabled={!composeYaml.trim() || composeBusy}
              onClick={onReview}
            >
              {composeBusy ? (
                <CircleNotch aria-hidden="true" className="size-3.5 motion-safe:animate-spin" />
              ) : (
                <ArrowRight aria-hidden="true" className="size-3.5" />
              )}
              Parse &amp; review
            </Button>
          </div>
        ) : (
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
        )}
      </div>
    </section>
  );
}
