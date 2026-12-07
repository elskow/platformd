import { Link } from "@tanstack/react-router";
import { ArrowLeft, ArrowRight, Check, CheckCircle2, ExternalLink, LoaderCircle, TriangleAlert } from "lucide-react";

import type { GithubInstallation } from "@/api/github";
import { FieldError } from "@/components/field";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Skeleton } from "@/components/ui/skeleton";

export function StepConnect({
  pending,
  error,
  installations,
  chosen,
  active,
  attachPending,
  attachTarget,
  installUrl,
  onChoose,
  onBack,
}: {
  pending: boolean;
  error: string | null;
  installations: GithubInstallation[];
  chosen: number | null;
  active: GithubInstallation | null;
  attachPending: boolean;
  attachTarget: number | undefined;
  installUrl: string | null;
  onChoose: (id: number) => void;
  onBack: () => void;
}) {
  return (
    <Card className="overflow-hidden !p-0">
      <CardContent className="!p-0">
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2/35 px-4 py-3">
          <div className="flex items-center gap-2">
            <CheckCircle2 aria-hidden="true" className="size-4 text-muted" />
            <span className="text-[13px] font-semibold text-fg">Step 4 of 4 - Choose Active Account</span>
          </div>

          {installUrl ? (
            <a
              href={installUrl}
              target="_blank"
              rel="noreferrer"
              className="inline-flex items-center gap-1 text-[12px] font-medium text-fg-2 transition-colors hover:text-fg"
            >
              <span>Add another account</span>
              <ExternalLink aria-hidden="true" className="size-3" />
            </a>
          ) : null}
        </div>

        <div className="flex flex-col gap-4 p-4">
          {pending ? (
            <div className="flex flex-col gap-3" role="status" aria-busy="true" aria-label="Loading installed GitHub accounts">
              <span className="sr-only">Loading installed GitHub accounts</span>
              <div className="flex items-center gap-2 py-1 text-[12.5px] text-fg-2">
                <LoaderCircle className="size-4 motion-safe:animate-spin" aria-hidden="true" />
                Loading installed GitHub accounts…
              </div>
              {[0, 1].map((index) => (
                <div
                  key={index}
                  className="flex min-w-0 flex-wrap items-center justify-between gap-3 rounded-control border border-border px-4 py-3"
                >
                  <div className="flex min-w-0 items-center gap-3">
                    <Skeleton className="size-8.5 rounded-full" />
                    <div className="flex flex-col gap-1.5">
                      <Skeleton className="h-4 w-32" />
                      <Skeleton className="h-3 w-24" />
                    </div>
                  </div>
                  <Skeleton className="h-8 w-32" />
                </div>
              ))}
            </div>
          ) : error ? (
            <FieldError>{error}</FieldError>
          ) : installations.length === 0 ? (
            <div className="flex flex-col gap-3 rounded-control border border-border bg-surface-2/35 p-4 sm:flex-row sm:items-center sm:justify-between">
              <div>
                <p className="m-0 text-[13px] font-medium text-fg">No accounts installed yet</p>
                <p className="m-0 mt-0.5 text-[12px] text-muted">
                  Go back to step 3 to install the GitHub App on an account or organization.
                </p>
              </div>
              <Button type="button" variant="primary" size="sm" onClick={onBack}>
                <ArrowLeft aria-hidden="true" />
                Go to Step 3
              </Button>
            </div>
          ) : (
            <>
              <p className="m-0 text-[12.5px] text-fg-2">
                Pick the GitHub account or organization used when syncing new projects:
              </p>

              <ul className="m-0 flex list-none flex-col gap-2 p-0">
                {installations.map((installation) => {
                  const selected = chosen === installation.id;
                  const pendingAttach = attachPending && attachTarget === installation.id;

                  return (
                    <li
                      key={installation.id}
                      className={`flex min-w-0 flex-wrap items-center justify-between gap-3 rounded-control border px-4 py-3 transition-colors ${
                        selected
                          ? "border-border-strong bg-surface-2/75"
                          : "border-border bg-surface hover:border-border-strong hover:bg-surface-2/35"
                      }`}
                    >
                      <div className="flex min-w-0 items-center gap-3">
                        <div
                          className={`grid size-8.5 shrink-0 place-items-center rounded-full border font-mono text-xs font-semibold ${
                            selected
                              ? "border-border-strong bg-surface text-fg"
                              : "border-border bg-surface-2 text-fg-2"
                          }`}
                        >
                          {installation.account.slice(0, 1).toUpperCase()}
                        </div>

                        <div className="min-w-0">
                          <div className="flex items-center gap-2">
                            <p className="m-0 truncate text-[13px] font-medium text-fg">{installation.account}</p>
                            {selected ? (
                              <span className="inline-flex h-4.5 items-center rounded-full border border-green/35 bg-green-soft px-1.5 text-[10.5px] font-medium text-fg">
                                Active
                              </span>
                            ) : null}
                          </div>
                          <p className="m-0 mt-0.5 font-mono text-[11px] text-muted">Installation #{installation.id}</p>
                        </div>
                      </div>

                      <Button
                        type="button"
                        size="sm"
                        variant={selected ? "default" : "primary"}
                        disabled={attachPending || selected}
                        onClick={() => onChoose(installation.id)}
                      >
                        {pendingAttach ? (
                          <LoaderCircle className="motion-safe:animate-spin" aria-hidden="true" />
                        ) : selected ? (
                          <Check aria-hidden="true" className="text-green" />
                        ) : null}
                        {pendingAttach ? "Connecting…" : selected ? "Connected" : "Use this account"}
                      </Button>
                    </li>
                  );
                })}
              </ul>
            </>
          )}

          <div className="flex items-start gap-2.5 rounded-control border border-border bg-surface-2/40 px-3.5 py-2.5 text-[12px] text-fg-2">
            <TriangleAlert className="mt-0.5 size-3.5 shrink-0 text-muted" aria-hidden="true" />
            <p className="m-0 leading-relaxed">
              Changing the active installation applies to future project syncs and does not modify existing project
              configurations.
            </p>
          </div>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-3 border-t border-border bg-surface-2/30 px-4 py-3">
          <Button type="button" variant="ghost" size="sm" onClick={onBack}>
            <ArrowLeft aria-hidden="true" />
            Back to install
          </Button>

          {active ? (
            <Button variant="primary" size="sm" asChild>
              <Link to="/apps">
                Done - Go to Apps
                <ArrowRight aria-hidden="true" />
              </Link>
            </Button>
          ) : null}
        </div>
      </CardContent>
    </Card>
  );
}
