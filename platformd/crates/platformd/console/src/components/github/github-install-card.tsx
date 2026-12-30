import { ArrowLeft, ArrowSquareOut, ArrowsClockwise, Check, CircleNotch, GitBranch } from "@phosphor-icons/react";

import type { GithubInstallation } from "@/api/github";
import { FieldError, Hint } from "@/components/field";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardFooter, CardHeader, CardTitle } from "@/components/ui/card";

export function GithubInstallCard({
  slug,
  installUrl,
  installations,
  chosen,
  pending,
  fetching,
  error,
  attachPending,
  attachTarget,
  onRefresh,
  onChoose,
  onBack,
}: {
  slug: string;
  installUrl: string | null;
  installations: GithubInstallation[];
  chosen: number | null;
  pending: boolean;
  fetching: boolean;
  error: string | null;
  attachPending: boolean;
  attachTarget: number | undefined;
  onRefresh: () => void;
  onChoose: (id: number) => void;
  onBack: () => void;
}) {
  return (
    <Card className="overflow-hidden">
      <CardHeader>
        <div className="flex items-center gap-2">
          <GitBranch aria-hidden="true" className="size-4 text-muted" />
          <CardTitle>Step 2 of 2 — Install &amp; connect</CardTitle>
        </div>
        <Button type="button" variant="ghost" size="xs" disabled={fetching} onClick={onRefresh}>
          <ArrowsClockwise
            aria-hidden="true"
            className={fetching ? "motion-safe:animate-spin" : undefined}
          />
          Refresh
        </Button>
      </CardHeader>

      <CardContent className="flex flex-col gap-4 p-4">
        <div className="flex flex-wrap items-center justify-between gap-3 rounded-control border border-border bg-surface-2/30 p-3.5">
          <p className="m-0 text-[13px] text-fg-2">
            Install <code className="font-mono text-fg">{slug || "your app"}</code> on GitHub, then select the account
            below.
          </p>
          {installUrl ? (
            <Button variant="primary" size="sm" asChild>
              <a href={installUrl} target="_blank" rel="noreferrer">
                <ArrowSquareOut aria-hidden="true" />
                Install on GitHub
              </a>
            </Button>
          ) : null}
        </div>

        {error ? <FieldError>{error}</FieldError> : null}

        {pending ? (
          <div className="flex items-center gap-2 py-2 text-[13px] text-muted">
            <CircleNotch aria-hidden="true" className="size-4 motion-safe:animate-spin" />
            Checking installations…
          </div>
        ) : installations.length === 0 ? (
          <Hint>No installations found yet. After installing on GitHub, click Refresh.</Hint>
        ) : (
          <ul className="m-0 flex list-none flex-col divide-y divide-border rounded-control border border-border p-0">
            {installations.map((installation) => {
              const selected = chosen === installation.id;
              const pendingAttach = attachPending && attachTarget === installation.id;
              return (
                <li
                  key={installation.id}
                  className="flex flex-wrap items-center justify-between gap-3 px-4 py-3"
                >
                  <div className="flex min-w-0 items-center gap-3">
                    <div className="grid size-8 shrink-0 place-items-center rounded-full border border-border bg-surface-2 font-mono text-[12px] font-semibold text-fg">
                      {installation.account.slice(0, 1).toUpperCase()}
                    </div>
                    <div className="min-w-0">
                      <p className="m-0 truncate text-[13px] font-medium text-fg">{installation.account}</p>
                      <p className="m-0 font-mono text-[11px] text-muted">#{installation.id}</p>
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
                      <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
                    ) : selected ? (
                      <Check aria-hidden="true" className="text-green" />
                    ) : null}
                    {pendingAttach ? "Connecting…" : selected ? "Connected" : "Use this account"}
                  </Button>
                </li>
              );
            })}
          </ul>
        )}
      </CardContent>

      <CardFooter>
        <Button type="button" variant="ghost" size="sm" onClick={onBack}>
          <ArrowLeft aria-hidden="true" />
          Back to credentials
        </Button>
      </CardFooter>
    </Card>
  );
}
