import { ArrowRight, ArrowSquareOut, Check, Copy, Sparkle } from "@phosphor-icons/react";

import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";

export function StepRegister({
  callbackUrl,
  copied,
  onCopy,
  onNext,
}: {
  callbackUrl: string;
  copied: boolean;
  onCopy: () => void;
  onNext: () => void;
}) {
  return (
    <Card className="overflow-hidden">
      <CardContent className="p-0">
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2/35 px-4 py-3">
          <div className="flex items-center gap-2">
            <Sparkle aria-hidden="true" className="size-4 text-muted" />
            <span className="text-[13px] font-semibold text-fg">Step 1 of 4 - Register a GitHub App</span>
          </div>
          <span className="inline-flex h-5 items-center rounded-full border border-border bg-surface px-2 font-mono text-[11px] text-muted">
            ~2 min
          </span>
        </div>

        <div className="flex flex-col gap-4 p-4">
          <p className="m-0 text-[12.5px] leading-relaxed text-fg-2">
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
                  <div className="mt-2 flex items-center justify-between gap-2 rounded-control border border-border bg-surface-2/60 px-3 py-1.5">
                    <code className="truncate font-mono text-[11.5px] text-fg">{callbackUrl}</code>
                    <button
                      type="button"
                      onClick={onCopy}
                      className="inline-flex h-6 shrink-0 items-center gap-1 rounded border border-border bg-surface px-2 text-[11px] font-medium text-fg-2 transition-colors hover:border-border-strong hover:text-fg"
                    >
                      {copied ? (
                        <Check aria-hidden="true" className="size-3 text-green" />
                      ) : (
                        <Copy aria-hidden="true" className="size-3" />
                      )}
                      <span>{copied ? "Copied" : "Copy"}</span>
                    </button>
                  </div>
                ) : null}
              </div>
            </li>

            <li className="flex items-start gap-3 p-3.5">
              <span className="mt-0.5 grid size-5 shrink-0 place-items-center rounded-full border border-border-strong bg-surface-2 font-mono text-[11px] font-semibold text-fg">
                C
              </span>
              <div className="min-w-0 flex-1">
                <p className="m-0 text-[13px] font-medium text-fg">Set permissions &amp; download private key</p>
                <p className="m-0 mt-1 text-[12px] leading-relaxed text-muted">
                  Uncheck <strong className="font-medium text-fg-2">Webhook → Active</strong>, then set{" "}
                  <strong className="font-medium text-fg-2">Repository permissions</strong> to:
                </p>
                <div className="mt-2 flex flex-wrap gap-2 font-mono text-[11.5px]">
                  <span className="rounded-md border border-border bg-surface-2 px-2 py-0.5 text-fg">
                    Contents: Read-only
                  </span>
                  <span className="rounded-md border border-border bg-surface-2 px-2 py-0.5 text-fg">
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
        </div>

        <div className="flex flex-wrap items-center justify-between gap-3 border-t border-border bg-surface-2/30 px-4 py-3">
          <span className="text-[12px] text-muted">Have your App ID, slug, and .pem key ready?</span>
          <Button type="button" variant="primary" size="sm" onClick={onNext}>
            Next: Enter credentials
            <ArrowRight aria-hidden="true" />
          </Button>
        </div>
      </CardContent>
    </Card>
  );
}
