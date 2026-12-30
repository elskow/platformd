import { ArrowSquareOut, Check, Copy } from "@phosphor-icons/react";
import { Link } from "@tanstack/react-router";

function CopyRow({
  label,
  caption,
  value,
  copied,
  onCopy,
}: {
  label: string;
  caption: string;
  value: string;
  copied: boolean;
  onCopy: () => void;
}) {
  return (
    <div className="flex flex-col gap-1">
      <div className="flex flex-wrap items-baseline justify-between gap-x-2">
        <span className="text-[12px] font-medium text-fg-2">{label}</span>
        <span className="text-[11px] text-faint">{caption}</span>
      </div>
      <div className="flex items-center justify-between gap-2 rounded-control border border-border/70 bg-bg/75 px-2.5 py-1.5">
        <code className="min-w-0 truncate font-mono text-[11.5px] text-fg">{value}</code>
        <button
          type="button"
          onClick={onCopy}
          aria-label={`Copy ${label}`}
          className="inline-flex shrink-0 cursor-pointer items-center gap-1 bg-transparent p-0 text-[11.5px] text-muted transition-colors hover:text-fg"
        >
          {copied ? (
            <Check aria-hidden="true" className="size-3.5 text-green" />
          ) : (
            <Copy aria-hidden="true" className="size-3.5" />
          )}
          <span className={copied ? "text-green" : undefined}>{copied ? "Copied" : "Copy"}</span>
        </button>
      </div>
    </div>
  );
}

function StepMarker({ number }: { number: number }) {
  return (
    <span className="grid size-5 shrink-0 place-items-center rounded-full border border-border bg-surface font-mono text-[11px] text-muted">
      {number}
    </span>
  );
}

export function GithubSetupGuide({
  callbackUrl,
  webhookUrl,
  copiedCallback,
  copiedWebhook,
  onCopyCallback,
  onCopyWebhook,
}: {
  callbackUrl: string;
  webhookUrl: string | null;
  copiedCallback: boolean;
  copiedWebhook: boolean;
  onCopyCallback: () => void;
  onCopyWebhook: () => void;
}) {
  return (
    <aside
      aria-label="GitHub App setup reference"
      className="flex min-w-0 flex-col gap-4 rounded-card border border-border/80 bg-surface-2/15 p-4 text-[12.5px]"
    >
      <div className="flex items-center justify-between gap-2">
        <h2 className="m-0 text-[13px] font-semibold text-fg">Setup reference</h2>
        <a
          href="https://github.com/settings/apps/new"
          target="_blank"
          rel="noreferrer"
          className="inline-flex shrink-0 items-center gap-1 text-[12px] text-muted no-underline transition-colors hover:text-fg"
        >
          <span>Open GitHub</span>
          <ArrowSquareOut aria-hidden="true" className="size-3" />
        </a>
      </div>

      <ol className="m-0 flex list-none flex-col gap-4 p-0">
        <li className="flex items-start gap-2.5">
          <StepMarker number={1} />
          <div className="flex min-w-0 flex-col gap-1">
            <span className="font-medium text-fg">Repository permissions</span>
            <span className="font-mono text-[11.5px] text-muted">
              Contents: Read · Metadata: Read
            </span>
          </div>
        </li>

        <li className="flex items-start gap-2.5">
          <StepMarker number={2} />
          <div className="flex min-w-0 flex-1 flex-col gap-3">
            <span className="font-medium text-fg">App URLs</span>

            {callbackUrl ? (
              <CopyRow
                label="Setup URL"
                caption="Redirect on update"
                value={callbackUrl}
                copied={copiedCallback}
                onCopy={onCopyCallback}
              />
            ) : null}

            {webhookUrl ? (
              <CopyRow
                label="Webhook URL"
                caption="JSON · Push events"
                value={webhookUrl}
                copied={copiedWebhook}
                onCopy={onCopyWebhook}
              />
            ) : (
              <div className="flex flex-col gap-0.5">
                <span className="text-[12px] font-medium text-fg-2">Webhook URL</span>
                <span className="text-[12px] leading-relaxed text-faint">
                  <Link
                    to="/admin/settings"
                    className="text-muted underline underline-offset-2 hover:text-fg"
                  >
                    Set Public URL in Settings
                  </Link>{" "}
                  to generate your webhook endpoint.
                </span>
              </div>
            )}
          </div>
        </li>

        <li className="flex items-start gap-2.5">
          <StepMarker number={3} />
          <div className="flex min-w-0 flex-col gap-1">
            <span className="font-medium text-fg">Generate private key</span>
            <p className="m-0 text-[12px] leading-relaxed text-muted">
              Download the <code className="font-mono text-[11.5px] text-fg-2">.pem</code> key from
              your GitHub App settings and upload or drop it into the form.
            </p>
          </div>
        </li>
      </ol>
    </aside>
  );
}
