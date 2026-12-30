import { ArrowSquareOut, Check, Copy } from "@phosphor-icons/react";
import { Link } from "@tanstack/react-router";

import { Button } from "@/components/ui/button";

function CopyLine({
  label,
  value,
  copied,
  onCopy,
}: {
  label: string;
  value: string;
  copied: boolean;
  onCopy: () => void;
}) {
  return (
    <div className="flex flex-col gap-1">
      <span className="text-[11.5px] font-medium text-muted">{label}</span>
      <div className="flex items-center justify-between gap-2 rounded-control border border-border bg-surface-2/40 px-2.5 py-1.5">
        <code className="truncate font-mono text-[12px] text-fg">{value}</code>
        <Button type="button" variant="ghost" size="xs" onClick={onCopy}>
          {copied ? <Check aria-hidden="true" className="text-green" /> : <Copy aria-hidden="true" />}
          <span>{copied ? "Copied" : "Copy"}</span>
        </Button>
      </div>
    </div>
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
    <div className="flex flex-col gap-3 rounded-control border border-border bg-surface-2/25 p-3.5 text-[12.5px] text-fg-2">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <span className="text-[12.5px] font-medium text-fg">
          1. Create a GitHub App with <code className="font-mono text-[11.5px]">Contents: Read</code> &amp;{" "}
          <code className="font-mono text-[11.5px]">Metadata: Read</code>
        </span>
        <Button variant="default" size="xs" asChild>
          <a href="https://github.com/settings/apps/new" target="_blank" rel="noreferrer">
            <ArrowSquareOut aria-hidden="true" />
            Open GitHub
          </a>
        </Button>
      </div>

      <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
        {callbackUrl ? (
          <CopyLine
            label="Setup URL (enable Redirect on update)"
            value={callbackUrl}
            copied={copiedCallback}
            onCopy={onCopyCallback}
          />
        ) : null}

        {webhookUrl ? (
          <CopyLine
            label="Webhook URL (application/json · Push events)"
            value={webhookUrl}
            copied={copiedWebhook}
            onCopy={onCopyWebhook}
          />
        ) : (
          <div className="flex flex-col justify-center gap-0.5">
            <span className="text-[11.5px] font-medium text-muted">Webhook URL (Push events)</span>
            <span className="text-[12px] text-faint">
              Set <strong className="font-medium text-fg-2">Public URL</strong> in{" "}
              <Link to="/admin/settings" className="text-fg-2 underline underline-offset-2 hover:text-fg">
                Settings
              </Link>{" "}
              to generate your webhook URL.
            </span>
          </div>
        )}
      </div>

      <p className="m-0 text-[12px] text-muted">
        2. Create the app, generate a private key (<code className="font-mono text-[11.5px]">.pem</code>), then enter
        the App ID, slug, and key below.
      </p>
    </div>
  );
}
