import { useRef } from "react";
import { ArrowRight, CircleNotch, Key, UploadSimple } from "@phosphor-icons/react";

import { FieldError, Hint } from "@/components/field";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardFooter, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Skeleton } from "@/components/ui/skeleton";
import { Textarea } from "@/components/ui/textarea";
import { GithubSetupGuide } from "./github-setup-guide";

export function GithubCredentialsForm({
  settingsPending,
  loadError,
  configured,
  hasWebhookSecret,
  appId,
  slug,
  privateKey,
  webhookSecret,
  validAppId,
  hasPemWarning,
  ready,
  saving,
  submitLabel,
  showGuideInline,
  callbackUrl,
  webhookUrl,
  copiedCallback,
  copiedWebhook,
  onCopyCallback,
  onCopyWebhook,
  onAppId,
  onSlug,
  onKey,
  onWebhookSecret,
  onSave,
}: {
  settingsPending: boolean;
  loadError: string | null;
  configured: boolean;
  hasWebhookSecret: boolean;
  appId: string;
  slug: string;
  privateKey: string;
  webhookSecret: string;
  validAppId: boolean;
  hasPemWarning: boolean;
  ready: boolean;
  saving: boolean;
  submitLabel: string;
  showGuideInline: boolean;
  callbackUrl: string;
  webhookUrl: string | null;
  copiedCallback: boolean;
  copiedWebhook: boolean;
  onCopyCallback: () => void;
  onCopyWebhook: () => void;
  onAppId: (value: string) => void;
  onSlug: (value: string) => void;
  onKey: (value: string) => void;
  onWebhookSecret: (value: string) => void;
  onSave: () => void;
}) {
  const pemInputRef = useRef<HTMLInputElement | null>(null);
  const trimmedAppId = appId.trim();

  const handlePemFile = async (event: React.ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    event.target.value = "";
    if (!file) return;
    const text = await file.text();
    onKey(text.trim());
  };

  return (
    <Card className="overflow-hidden">
      <CardHeader>
        <div className="flex items-center gap-2">
          <Key aria-hidden="true" className="size-4 text-muted" />
          <CardTitle>{configured ? "App credentials" : "Step 1 of 2 — App & credentials"}</CardTitle>
        </div>
        {configured ? (
          <span className="font-mono text-[11.5px] text-green">Key on disk</span>
        ) : null}
      </CardHeader>

      <CardContent className="p-0">
        {settingsPending ? (
          <div className="flex flex-col gap-4 p-4" role="status" aria-busy="true" aria-label="Loading credentials">
            <Skeleton className="h-20 w-full" />
            <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
              <Skeleton className="h-8 w-full" />
              <Skeleton className="h-8 w-full" />
            </div>
            <Skeleton className="h-24 w-full" />
          </div>
        ) : loadError ? (
          <div className="p-4">
            <FieldError>{loadError}</FieldError>
          </div>
        ) : (
          <form
            onSubmit={(event) => {
              event.preventDefault();
              onSave();
            }}
          >
            <div className="flex flex-col gap-4 p-4">
              {showGuideInline ? (
                <GithubSetupGuide
                  callbackUrl={callbackUrl}
                  webhookUrl={webhookUrl}
                  copiedCallback={copiedCallback}
                  copiedWebhook={copiedWebhook}
                  onCopyCallback={onCopyCallback}
                  onCopyWebhook={onCopyWebhook}
                />
              ) : (
                <details className="group rounded-control border border-border bg-surface-2/20">
                  <summary className="cursor-pointer select-none px-3.5 py-2 text-[12.5px] font-medium text-fg-2 hover:text-fg">
                    GitHub App setup guide
                  </summary>
                  <div className="border-t border-border p-3">
                    <GithubSetupGuide
                      callbackUrl={callbackUrl}
                      webhookUrl={webhookUrl}
                      copiedCallback={copiedCallback}
                      copiedWebhook={copiedWebhook}
                      onCopyCallback={onCopyCallback}
                      onCopyWebhook={onCopyWebhook}
                    />
                  </div>
                </details>
              )}

              <div className="grid grid-cols-1 gap-x-5 gap-y-4 sm:grid-cols-2">
                <div className="flex flex-col gap-1.5">
                  <Label htmlFor="github-app-id">App ID</Label>
                  <Input
                    id="github-app-id"
                    value={appId}
                    inputMode="numeric"
                    autoComplete="off"
                    placeholder="123456"
                    aria-invalid={trimmedAppId !== "" && !validAppId ? true : undefined}
                    onChange={(event) => onAppId(event.target.value)}
                    className="font-mono aria-[invalid=true]:border-red"
                  />
                  {trimmedAppId !== "" && !validAppId ? (
                    <FieldError>App ID must be a positive integer.</FieldError>
                  ) : (
                    <Hint>Found under About on your GitHub App settings page.</Hint>
                  )}
                </div>

                <div className="flex flex-col gap-1.5">
                  <Label htmlFor="github-slug">App slug</Label>
                  <Input
                    id="github-slug"
                    value={slug}
                    autoComplete="off"
                    spellCheck={false}
                    placeholder="platformd"
                    onChange={(event) => onSlug(event.target.value)}
                    className="font-mono"
                  />
                  <Hint>The URL identifier of your GitHub App.</Hint>
                </div>
              </div>

              <div className="flex flex-col gap-1.5">
                <div className="flex items-center justify-between gap-2">
                  <Label htmlFor="github-private-key">Private key (.pem)</Label>
                  <div>
                    <input
                      ref={pemInputRef}
                      type="file"
                      accept=".pem,.key,application/x-pem-file,text/plain"
                      className="sr-only"
                      onChange={(event) => void handlePemFile(event)}
                    />
                    <Button type="button" variant="ghost" size="xs" onClick={() => pemInputRef.current?.click()}>
                      <UploadSimple aria-hidden="true" />
                      <span>Upload .pem</span>
                    </Button>
                  </div>
                </div>

                <Textarea
                  id="github-private-key"
                  value={privateKey}
                  autoComplete="off"
                  spellCheck={false}
                  rows={4}
                  aria-invalid={hasPemWarning ? true : undefined}
                  placeholder={
                    configured
                      ? "Leave blank to keep the existing key on disk."
                      : "-----BEGIN RSA PRIVATE KEY-----\n..."
                  }
                  onChange={(event) => onKey(event.target.value)}
                  className="min-h-[6rem] resize-y font-mono text-[12px] leading-[1.55] aria-[invalid=true]:border-red"
                />
                {hasPemWarning ? (
                  <FieldError>
                    Expected a PEM-encoded key starting with <code className="font-mono">-----BEGIN</code>.
                  </FieldError>
                ) : (
                  <Hint>Stored with mode 0600 and never returned by the API.</Hint>
                )}
              </div>

              <div className="flex max-w-md flex-col gap-1.5">
                <div className="flex items-center justify-between gap-2">
                  <Label htmlFor="github-webhook-secret">Webhook secret</Label>
                  <span className="font-mono text-[11px] text-faint">
                    {hasWebhookSecret ? "Configured" : "Optional"}
                  </span>
                </div>
                <Input
                  id="github-webhook-secret"
                  type="password"
                  value={webhookSecret}
                  autoComplete="new-password"
                  spellCheck={false}
                  placeholder={hasWebhookSecret ? "Leave blank to keep current secret" : "Shared webhook secret"}
                  onChange={(event) => onWebhookSecret(event.target.value)}
                  className="font-mono"
                />
                <Hint>Verifies X-Hub-Signature-256 on incoming Push webhooks.</Hint>
              </div>
            </div>

            <CardFooter className="justify-end">
              <Button type="submit" variant="primary" size="sm" disabled={!ready || saving}>
                {saving ? <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" /> : null}
                {saving ? "Saving…" : submitLabel}
                {!saving && !configured ? <ArrowRight aria-hidden="true" /> : null}
              </Button>
            </CardFooter>
          </form>
        )}
      </CardContent>
    </Card>
  );
}
