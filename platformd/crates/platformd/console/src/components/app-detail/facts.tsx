import { Link } from "@tanstack/react-router";
import { useState } from "react";
import { ArrowSquareOut, Check, Copy, HardDrive, Stack } from "@phosphor-icons/react";

import type { AppDetail } from "../../api/client";
import { Button } from "@/components/ui/button";

export function Facts({ app }: { app: AppDetail }) {
  const [copiedImage, setCopiedImage] = useState(false);

  const shortImage = app.image.replace(/@sha256:[0-9a-f]+$/i, "");
  const hasDigest = shortImage !== app.image;

  const copyImage = () => {
    if (typeof navigator === "undefined" || !navigator.clipboard) return;
    void navigator.clipboard.writeText(app.image).then(() => {
      setCopiedImage(true);
      window.setTimeout(() => setCopiedImage(false), 1600);
    });
  };

  return (
    <dl className="m-0 grid grid-cols-1 divide-y divide-border sm:grid-cols-2 sm:divide-y-0 lg:grid-cols-4 lg:divide-x">
      <div className="px-4 py-3.5">
        <dt className="flex items-center gap-1.5 text-[11px] font-medium uppercase tracking-[0.06em] text-muted">
          <Stack aria-hidden="true" className="size-3.5 text-faint" />
          Deployment
        </dt>
        <dd className="m-0 mt-1.5 min-w-0 truncate text-[13px]">
          {app.deployment ? (
            <Button variant="link" size="link" asChild className="font-mono text-[12.5px]">
              <Link to="/apps" hash={`deploy-${app.deployment}`}>
                {app.deployment}
              </Link>
            </Button>
          ) : (
            <span className="text-muted">Ungrouped</span>
          )}
        </dd>
      </div>

      <div className="px-4 py-3.5 sm:border-l sm:border-border lg:border-l-0">
        <dt className="flex items-center gap-1.5 text-[11px] font-medium uppercase tracking-[0.06em] text-muted">
          <ArrowSquareOut aria-hidden="true" className="size-3.5 text-faint" />
          Route
        </dt>
        <dd className="m-0 mt-1.5 min-w-0 truncate text-[13px]">
          {app.url ? (
            <a
              className="inline-flex max-w-full items-center gap-1 truncate font-mono text-[12px] text-fg-2 underline-offset-4 hover:text-fg hover:underline"
              href={app.url}
              target="_blank"
              rel="noreferrer"
              title={app.url}
            >
              <span className="truncate">{app.url.replace(/^https?:\/\//, "")}</span>
              <ArrowSquareOut aria-hidden="true" className="size-3 shrink-0 text-muted" />
            </a>
          ) : (
            <span className="text-[12.5px] text-muted">No route for {app.kind} apps</span>
          )}
        </dd>
      </div>

      <div className="px-4 py-3.5 sm:border-t sm:border-border lg:border-t-0">
        <dt className="flex items-center gap-1.5 text-[11px] font-medium uppercase tracking-[0.06em] text-muted">
          Image
        </dt>
        <dd className="m-0 mt-1.5 flex min-w-0 items-center gap-1.5">
          <code
            title={app.image}
            className="min-w-0 truncate rounded-code border border-border bg-surface-2 px-1.5 py-0.5 font-mono text-[11.5px] text-fg-2"
          >
            {shortImage}
          </code>
          <button
            type="button"
            onClick={copyImage}
            aria-label={hasDigest ? "Copy full image reference with digest" : "Copy image reference"}
            title={hasDigest ? "Copy full image reference with digest" : "Copy image reference"}
            className="inline-flex size-6 shrink-0 items-center justify-center rounded-md border border-transparent text-muted transition-colors hover:border-border hover:bg-surface-2 hover:text-fg"
          >
            {copiedImage ? (
              <Check aria-hidden="true" className="size-3.5 text-green" />
            ) : (
              <Copy aria-hidden="true" className="size-3.5" />
            )}
          </button>
        </dd>
      </div>

      <div className="px-4 py-3.5 sm:border-l sm:border-t sm:border-border lg:border-l-0 lg:border-t-0">
        <dt className="flex items-center gap-1.5 text-[11px] font-medium uppercase tracking-[0.06em] text-muted">
          <HardDrive aria-hidden="true" className="size-3.5 text-faint" />
          Backup
        </dt>
        <dd className="m-0 mt-1.5 min-w-0 truncate text-[12.5px]">
          {app.has_backup ? (
            <span className="text-fg-2">{app.backup_label}</span>
          ) : (
            <Link
              to="/apps/$name/edit"
              hash="backups"
              params={{ name: app.name }}
              className="text-muted underline decoration-border underline-offset-4 transition-colors hover:text-fg"
            >
              Not configured · Set schedule
            </Link>
          )}
        </dd>
      </div>
    </dl>
  );
}
