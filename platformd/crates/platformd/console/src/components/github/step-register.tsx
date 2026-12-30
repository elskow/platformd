import { ArrowRight, ArrowSquareOut, Check, Copy, Sparkle } from "@phosphor-icons/react";
import { Link } from "@tanstack/react-router";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardFooter, CardHeader, CardTitle } from "@/components/ui/card";

export function StepRegister({
  callbackUrl,
  webhookUrl,
  copied,
  copiedWebhook,
  onCopy,
  onCopyWebhook,
  onNext,
}: {
  callbackUrl: string;
  webhookUrl: string | null;
  copied: boolean;
  copiedWebhook: boolean;
  onCopy: () => void;
  onCopyWebhook: () => void;
  onNext: () => void;
}) {
  return (
    <Card className="overflow-hidden">
      <CardHeader>
        <div className="flex items-center gap-2">
          <Sparkle aria-hidden="true" className="size-4 text-muted" />
          <CardTitle>Step 1 of 4 - Register a GitHub App</CardTitle>
        </div>
        <Badge variant="neutral" className="bg-surface font-mono">
          ~2 min
        </Badge>
      </CardHeader>
      <CardContent className="flex flex-col gap-4 p-4">
          <p className="m-0 text-[13px] leading-relaxed text-fg-2">
            platformd authenticates as a GitHub App rather than a personal token so repository access stays scoped and
            auditable.
          </p>

          <ol className="m-0 flex list-none flex-col divide-y divide-border rounded-control border border-border bg-surface p-0">
            <li className="flex items-start gap-3 p-3.5">
              <span className="mt-0.5 grid size-5 shrink-0 place-items-center rounded-full border border-border-strong bg-surface-2 font-mono text-[11px] font-semibold text-fg">
                A
              </span>
              <div className="min-w-0 flex-1">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <p className="m-0 text-[13px] font-medium text-fg">Open GitHub App registration</p>
                  <Button variant="default" size="sm" asChild>
                    <a href="https://github.com/settings/apps/new" target="_blank" rel="noreferrer">
                      <ArrowSquareOut aria-hidden="true" />
                      Open GitHub
                    </a>
                  </Button>
                </div>
                <p className="m-0 mt-1 text-[12px] leading-relaxed text-muted">
                  Enter an app name (such as <code className="font-mono text-fg-2">platformd</code>) and any Homepage
                  URL.
                </p>
              </div>
            </li>

            <li className="flex items-start gap-3 p-3.5">
              <span className="mt-0.5 grid size-5 shrink-0 place-items-center rounded-full border border-border-strong bg-surface-2 font-mono text-[11px] font-semibold text-fg">
                B
              </span>
              <div className="min-w-0 flex-1">
                <p className="m-0 text-[13px] font-medium text-fg">Configure the post-installation redirect</p>
                <p className="m-0 mt-1 text-[12px] leading-relaxed text-muted">
                  Under <strong className="font-medium text-fg-2">Post installation</strong>, paste this{" "}
                  <strong className="font-medium text-fg-2">Setup URL</strong> and enable{" "}
                  <strong className="font-medium text-fg-2">Redirect on update</strong>:
                </p>

                {callbackUrl ? (
                  <div className="mt-2 flex items-center justify-between gap-2 rounded-control border border-border bg-surface-2/50 px-3 py-1.5">
                    <code className="truncate font-mono text-[12px] text-fg">{callbackUrl}</code>
                    <Button type="button" variant="default" size="xs" onClick={onCopy}>
                      {copied ? (
                        <Check aria-hidden="true" className="text-green" />
                      ) : (
                        <Copy aria-hidden="true" />
                      )}
                      <span>{copied ? "Copied" : "Copy"}</span>
                    </Button>
                  </div>
                ) : null}
              </div>
            </li>

            <li className="flex items-start gap-3 p-3.5">
              <span className="mt-0.5 grid size-5 shrink-0 place-items-center rounded-full border border-border-strong bg-surface-2 font-mono text-[11px] font-semibold text-fg">
                C
              </span>
              <div className="min-w-0 flex-1">
                <p className="m-0 text-[13px] font-medium text-fg">Configure webhooks, permissions &amp; private key</p>
                <p className="m-0 mt-1 text-[12px] leading-relaxed text-muted">
                  Enable <strong className="font-medium text-fg-2">Webhook → Active</strong>, set content type to{" "}
                  <code className="font-mono text-fg-2">application/json</code>, and subscribe to{" "}
                  <strong className="font-medium text-fg-2">Push</strong> and{" "}
                  <strong className="font-medium text-fg-2">Pull request</strong> events:
                </p>
                {webhookUrl ? (
                  <div className="mt-2 flex items-center justify-between gap-2 rounded-control border border-border bg-surface-2/50 px-3 py-1.5">
                    <code className="truncate font-mono text-[12px] text-fg">{webhookUrl}</code>
                    <Button type="button" variant="default" size="xs" onClick={onCopyWebhook}>
                      {copiedWebhook ? (
                        <Check aria-hidden="true" className="text-green" />
                      ) : (
                        <Copy aria-hidden="true" />
                      )}
                      <span>{copiedWebhook ? "Copied" : "Copy"}</span>
                    </Button>
                  </div>
                ) : (
                  <p className="m-0 mt-1.5 text-[12px] text-faint">
                    Set <strong className="font-medium text-fg-2">Public URL</strong> in{" "}
                    <Link to="/admin/settings" className="text-fg-2 underline underline-offset-2 hover:text-fg">
                      Settings
                    </Link>{" "}
                    to display your public webhook URL here.
                  </p>
                )}
                <p className="m-0 mt-2 text-[12px] leading-relaxed text-muted">
                  Then set <strong className="font-medium text-fg-2">Repository permissions</strong> to:
                </p>
                <div className="mt-2 flex flex-wrap gap-2 font-mono text-[11px]">
                  <span className="rounded-code border border-border bg-surface-2 px-2 py-0.5 text-fg">
                    Contents: Read-only
                  </span>
                  <span className="rounded-code border border-border bg-surface-2 px-2 py-0.5 text-fg">
                    Metadata: Read-only
                  </span>
                </div>
                <p className="m-0 mt-2 text-[12px] leading-relaxed text-muted">
                  Click <strong className="font-medium text-fg-2">Create GitHub App</strong>, then scroll to{" "}
                  <strong className="font-medium text-fg-2">Private keys</strong> and click{" "}
                  <strong className="font-medium text-fg-2">Generate a private key</strong> to download the{" "}
                  <code className="font-mono text-fg-2">.pem</code> file.
                </p>
              </div>
            </li>
          </ol>
      </CardContent>

      <CardFooter>
        <span className="text-[12px] text-muted">Have your App ID, slug, and .pem key ready?</span>
        <Button type="button" variant="primary" size="sm" onClick={onNext}>
          Next: Enter credentials
          <ArrowRight aria-hidden="true" />
        </Button>
      </CardFooter>
    </Card>
  );
}
