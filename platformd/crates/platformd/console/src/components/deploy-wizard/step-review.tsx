import { ArrowLeft, CircleNotch, Cube, PencilSimple, WarningCircle } from "@phosphor-icons/react";

import type { ApiError } from "@/api/client";
import { Button } from "@/components/ui/button";
import type { MemberForm } from "@/routes/member-form";

const REVIEW_GRID =
  "grid grid-cols-[minmax(0,1.1fr)_5.5rem_6.5rem_minmax(0,1.2fr)_minmax(0,1.1fr)_4.5rem] items-center gap-x-4 gap-y-2 [@media(max-width:820px)]:flex [@media(max-width:820px)]:flex-col [@media(max-width:820px)]:items-stretch";

export function StepReview({
  deployment,
  dnsSuffix = "",
  filledCount,
  entries,
  serverError,
  allProblems,
  pending,
  pendingLabel = "Deploying...",
  disabled,
  onEdit,
  onBack,
  onDeploy,
}: {
  deployment: string;
  dnsSuffix?: string;
  filledCount: number;
  entries: { member: MemberForm; index: number }[];
  serverError: ApiError | null;
  allProblems: [string, string][];
  pending: boolean;
  pendingLabel?: string;
  disabled: boolean;
  onEdit: (index: number) => void;
  onBack: () => void;
  onDeploy: () => void;
}) {
  return (
    <section className="overflow-hidden rounded-card border border-border bg-surface">
      <div className="flex items-center justify-between gap-2 border-b border-border bg-surface-2/50 px-4 py-2.5">
        <div className="flex items-center gap-2">
          <Cube className="size-3.5 text-faint" aria-hidden="true" />
          <h2 className="m-0 font-mono text-[13px] font-medium text-fg">{deployment}</h2>
          <span className="inline-flex h-4.5 items-center rounded-full border border-border bg-bg px-2 font-mono text-[11px] tabular-nums text-muted">
            {filledCount} {filledCount === 1 ? "app" : "apps"}
          </span>
        </div>
        <span className="font-mono text-[11px] text-faint">Starts together</span>
      </div>

      <div
        aria-hidden="true"
        className={`${REVIEW_GRID} border-b border-border bg-surface-2/30 px-4 py-1.5 text-[11px] font-medium text-faint [@media(max-width:820px)]:hidden`}
      >
        <span>App</span>
        <span>Kind</span>
        <span>Port</span>
        <span>Domain</span>
        <span>Image</span>
        <span className="text-right">Edit</span>
      </div>

      <ul className="m-0 list-none divide-y divide-border p-0">
        {entries.map(({ member, index }) => {
          const displayImage = member.image.replace(/@sha256:[0-9a-f]+$/i, "");
          const domain =
            member.kind === "web" && member.expose_route
              ? member.route_host.trim() || (dnsSuffix ? `${member.name}.${dnsSuffix}` : member.name)
              : null;
          const portLabel =
            member.kind === "job"
              ? "—"
              : member.port.trim()
                ? `:${member.port.trim()}`
                : member.kind === "web"
                  ? ":8080"
                  : "—";
          return (
            <li
              key={`${member.name}-${index}`}
              className="px-4 py-3 transition-colors duration-120 ease-quiet hover:bg-surface-2/50"
            >
              <div className={REVIEW_GRID}>
                <div className="min-w-0">
                  <span className="block truncate font-mono text-[13px] font-medium text-fg">{member.name}</span>
                  {member.command.trim() ? (
                    <span title={member.command} className="block truncate font-mono text-[11px] text-faint">
                      $ {member.command.trim()}
                    </span>
                  ) : null}
                </div>
                <div>
                  <span className="inline-flex items-center rounded-control border border-border bg-surface-2/50 px-1.5 py-px font-mono text-[11px] text-muted">
                    {member.kind}
                  </span>
                </div>
                <span className="font-mono text-[12px] tabular-nums text-fg-2">{portLabel}</span>
                <span
                  title={domain ? `https://${domain}` : "Internal only"}
                  className="truncate font-mono text-[12px] text-fg-2"
                >
                  {domain ?? <span className="text-faint">Internal</span>}
                </span>
                <span title={member.image} className="truncate font-mono text-[12px] text-muted">
                  {displayImage || "No image set"}
                </span>
                <div className="flex justify-end [@media(max-width:820px)]:justify-start">
                  <Button
                    type="button"
                    variant="ghost"
                    size="sm"
                    className="h-7 gap-1 px-2 text-[12px] text-muted hover:text-fg"
                    onClick={() => onEdit(index)}
                  >
                    <PencilSimple className="size-3" aria-hidden="true" />
                    Edit
                  </Button>
                </div>
              </div>
            </li>
          );
        })}
      </ul>

      {serverError || allProblems.length > 0 ? (
        <div className="border-t border-border bg-surface-2/50 px-4 py-3" role="alert">
          {serverError ? (
            <p className="m-0 flex items-center gap-2 text-[12px] font-medium text-red">
              <WarningCircle className="size-3.5 shrink-0" aria-hidden="true" />
              <span>{serverError.message}</span>
            </p>
          ) : null}
          {allProblems.length > 0 ? (
            <ul className="m-0 mt-1.5 flex list-none flex-col gap-1 p-0 text-[12px] text-red">
              {allProblems.map(([key, message]) => {
                const match = key.match(/^members\[(\d+)\]\.(.+)$/);
                const member = match ? entries.find((entry) => entry.index === Number(match[1]))?.member : null;
                const prefix = match ? `${member?.name || `app-${Number(match[1]) + 1}`} (${match[2]})` : key;
                return (
                  <li key={key} className="flex flex-wrap items-center justify-between gap-2">
                    <span>
                      <span className="font-mono">{prefix}</span>: {message}
                    </span>
                    {match ? (
                      <button
                        type="button"
                        onClick={() => onEdit(Number(match[1]))}
                        className="cursor-pointer font-medium text-fg underline underline-offset-2"
                      >
                        Fix in step 2
                      </button>
                    ) : null}
                  </li>
                );
              })}
            </ul>
          ) : null}
        </div>
      ) : null}

      <div className="flex flex-wrap items-center justify-between gap-3 border-t border-border bg-surface-2/30 px-4 py-2.5">
        <Button
          type="button"
          variant="ghost"
          size="default"
          className="text-muted hover:text-fg"
          disabled={pending}
          onClick={onBack}
        >
          <ArrowLeft aria-hidden="true" className="size-3.5" />
          Back
        </Button>

        <Button
          type="button"
          variant="primary"
          size="default"
          disabled={disabled}
          onClick={onDeploy}
        >
          {pending ? (
            <CircleNotch aria-hidden="true" className="size-3.5 motion-safe:animate-spin" />
          ) : (
            <Cube aria-hidden="true" className="size-3.5" />
          )}
          {pending ? pendingLabel : `Deploy ${filledCount} ${filledCount === 1 ? "app" : "apps"}`}
        </Button>
      </div>
    </section>
  );
}
