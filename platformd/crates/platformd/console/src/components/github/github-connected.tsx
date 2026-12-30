import { Link } from "@tanstack/react-router";
import {
  ArrowRight,
  ArrowSquareOut,
  ArrowsClockwise,
  Check,
  CircleNotch,
  Copy,
  GitBranch,
  Key,
} from "@phosphor-icons/react";

import type { GithubInstallation } from "@/api/github";
import { FieldError } from "@/components/field";
import { StatusDot } from "@/components/status-dot";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";

export function GithubConnectedView({
  slug,
  installUrl,
  webhookUrl,
  hasWebhookSecret,
  copiedWebhook,
  onCopyWebhook,
  installations,
  chosen,
  active,
  fetching,
  error,
  attachPending,
  attachTarget,
  onRefresh,
  onChoose,
}: {
  slug: string;
  installUrl: string | null;
  webhookUrl: string | null;
  hasWebhookSecret: boolean;
  copiedWebhook: boolean;
  onCopyWebhook: () => void;
  installations: GithubInstallation[];
  chosen: number | null;
  active: GithubInstallation;
  fetching: boolean;
  error: string | null;
  attachPending: boolean;
  attachTarget: number | undefined;
  onRefresh: () => void;
  onChoose: (id: number) => void;
}) {
  return (
    <div className="flex flex-col gap-4">
      <Card className="overflow-hidden">
        <CardHeader>
          <div className="flex items-center gap-2">
            <GitBranch aria-hidden="true" className="size-4 text-muted" />
            <CardTitle>Connected account</CardTitle>
          </div>
          <div className="flex items-center gap-2">
            <Button type="button" variant="ghost" size="xs" disabled={fetching} onClick={onRefresh}>
              <ArrowsClockwise
                aria-hidden="true"
                className={fetching ? "motion-safe:animate-spin" : undefined}
              />
              Refresh
            </Button>
            {installUrl ? (
              <Button variant="ghost" size="xs" asChild>
                <a href={installUrl} target="_blank" rel="noreferrer">
                  Add account
                  <ArrowSquareOut aria-hidden="true" />
                </a>
              </Button>
            ) : null}
          </div>
        </CardHeader>

        <CardContent className="flex flex-col gap-4 p-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex min-w-0 items-center gap-3">
              <div className="grid size-9 shrink-0 place-items-center rounded-full border border-border-strong bg-surface-2 font-mono text-[13px] font-semibold text-fg">
                {active.account.slice(0, 1).toUpperCase()}
              </div>
              <div className="min-w-0">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="truncate text-[14px] font-semibold text-fg">{active.account}</span>
                  <StatusDot lifecycle="running">connected</StatusDot>
                </div>
                <div className="mt-0.5 flex flex-wrap items-center gap-x-2 font-mono text-[11.5px] text-muted">
                  <span>#{active.id}</span>
                  {slug ? (
                    <a
                      href={`https://github.com/apps/${slug}`}
                      target="_blank"
                      rel="noreferrer"
                      className="inline-flex items-center gap-1 text-muted no-underline hover:text-fg hover:underline"
                    >
                      <span>{slug}</span>
                      <ArrowSquareOut aria-hidden="true" className="size-3" />
                    </a>
                  ) : null}
                </div>
              </div>
            </div>

            <Button variant="primary" size="sm" asChild>
              <Link to="/projects/new">
                Connect repository
                <ArrowRight aria-hidden="true" />
              </Link>
            </Button>
          </div>

          {error ? <FieldError>{error}</FieldError> : null}

          {installations.length > 1 ? (
            <div className="border-t border-border pt-3">
              <p className="m-0 mb-2 text-[12px] text-muted">Switch active installation for future project syncs:</p>
              <ul className="m-0 flex list-none flex-col divide-y divide-border rounded-control border border-border p-0">
                {installations.map((item) => {
                  const selected = item.id === chosen;
                  const pendingAttach = attachPending && attachTarget === item.id;
                  return (
                    <li
                      key={item.id}
                      className="flex flex-wrap items-center justify-between gap-2 px-3 py-2 text-[12.5px]"
                    >
                      <span className="flex items-center gap-2">
                        <span className="font-medium text-fg">{item.account}</span>
                        <span className="font-mono text-[11px] text-faint">#{item.id}</span>
                      </span>
                      {selected ? (
                        <span className="inline-flex items-center gap-1 font-mono text-[11.5px] text-green">
                          <Check aria-hidden="true" className="size-3.5" />
                          Active
                        </span>
                      ) : (
                        <Button
                          type="button"
                          variant="default"
                          size="xs"
                          disabled={attachPending}
                          onClick={() => onChoose(item.id)}
                        >
                          {pendingAttach ? (
                            <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
                          ) : null}
                          {pendingAttach ? "Switching…" : "Use account"}
                        </Button>
                      )}
                    </li>
                  );
                })}
              </ul>
            </div>
          ) : null}
        </CardContent>
      </Card>

      <Card className="overflow-hidden">
        <CardHeader>
          <div className="flex items-center gap-2">
            <Key aria-hidden="true" className="size-4 text-muted" />
            <CardTitle>Webhook</CardTitle>
          </div>
          <span className={`font-mono text-[11.5px] ${hasWebhookSecret ? "text-green" : "text-faint"}`}>
            {hasWebhookSecret ? "Secret configured" : "No secret set"}
          </span>
        </CardHeader>
        <CardContent className="flex flex-col gap-2 p-4">
          {webhookUrl ? (
            <div className="flex items-center justify-between gap-2 rounded-control border border-border bg-surface-2/40 px-3 py-2">
              <code className="truncate font-mono text-[12px] text-fg">{webhookUrl}</code>
              <Button type="button" variant="ghost" size="xs" onClick={onCopyWebhook}>
                {copiedWebhook ? <Check aria-hidden="true" className="text-green" /> : <Copy aria-hidden="true" />}
                <span>{copiedWebhook ? "Copied" : "Copy"}</span>
              </Button>
            </div>
          ) : (
            <p className="m-0 text-[12.5px] text-muted">
              Set <strong className="font-medium text-fg">Public URL</strong> in{" "}
              <Link to="/admin/settings" className="text-fg underline underline-offset-2 hover:no-underline">
                Settings
              </Link>{" "}
              to display your webhook URL.
            </p>
          )}
          <p className="m-0 text-[12px] text-faint">
            Content type <code className="font-mono text-fg-2">application/json</code> · subscribe to{" "}
            <strong className="font-medium text-fg-2">Push</strong> events.
          </p>
        </CardContent>
      </Card>
    </div>
  );
}
