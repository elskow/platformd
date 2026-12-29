import { Link } from "@tanstack/react-router";
import { ArrowSquareOut, Check } from "@phosphor-icons/react";

import { FieldError } from "@/components/field";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";
import type { InstallationOption } from "./source-options";

interface InstallationPickerProps {
  configured: boolean;
  installUrl: string | null;
  installations: readonly InstallationOption[];
  active: number | null;
  onChoose: (id: number) => void;
  loading: boolean;
  error: string | null;
}

export function InstallationPicker({
  configured,
  installUrl,
  installations,
  active,
  onChoose,
  loading,
  error,
}: InstallationPickerProps) {
  if (!configured) {
    return (
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-control border border-border bg-surface-2/35 px-3.5 py-3">
        <div>
          <p className="m-0 text-[12.5px] font-medium text-fg">GitHub App not configured</p>
          <p className="m-0 mt-0.5 text-[12px] text-muted">
            An owner must register and connect a GitHub App before repositories can be imported.
          </p>
        </div>
        <Button variant="primary" size="sm" asChild>
          <Link to="/admin/github">Configure GitHub</Link>
        </Button>
      </div>
    );
  }

  if (loading) {
    return (
      <div className="flex flex-wrap gap-2.5">
        <Skeleton className="h-10 w-48" />
        <Skeleton className="h-10 w-48" />
      </div>
    );
  }

  if (error) {
    return <FieldError>{error}</FieldError>;
  }

  if (installations.length === 0) {
    return (
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-control border border-border bg-surface-2/35 px-3.5 py-3">
        <div>
          <p className="m-0 text-[12.5px] font-medium text-fg">No GitHub installations available</p>
          <p className="m-0 mt-0.5 text-[12px] text-muted">
            Install the GitHub App on an account or organization to grant repository access.
          </p>
        </div>
        {installUrl ? (
          <Button variant="primary" size="sm" asChild>
            <a href={installUrl} target="_blank" rel="noreferrer">
              <ArrowSquareOut aria-hidden="true" />
              Install on GitHub
            </a>
          </Button>
        ) : null}
      </div>
    );
  }

  return (
    <div className="flex flex-wrap items-center gap-2.5">
      {installations.map((item) => {
        const selected = active === item.id;
        return (
          <button
            key={item.id}
            type="button"
            aria-pressed={selected}
            onClick={() => onChoose(item.id)}
            className={`inline-flex h-10 items-center gap-2.5 rounded-control border px-3.5 text-[12.5px] transition-colors ${
              selected
                ? "border-fg bg-fg text-bg"
                : "border-border-strong bg-surface text-fg hover:bg-surface-2/65"
            }`}
          >
            <span
              className={`grid size-5 shrink-0 place-items-center rounded-full font-mono text-[10.5px] font-semibold ${
                selected ? "bg-bg/15 text-bg" : "border border-border bg-surface-2 text-fg-2"
              }`}
            >
              {selected ? <Check aria-hidden="true" className="size-3" /> : item.account.slice(0, 1).toUpperCase()}
            </span>
            <span className="font-medium">{item.account}</span>
            <span
              className={`rounded px-1.5 py-0.5 font-mono text-[10.5px] ${
                selected ? "bg-bg/15 text-bg/90" : "bg-surface-2 text-muted"
              }`}
            >
              #{item.id}
            </span>
          </button>
        );
      })}
    </div>
  );
}

