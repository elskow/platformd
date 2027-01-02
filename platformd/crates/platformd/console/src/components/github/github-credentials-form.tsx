import { useRef, useState } from "react";
import { ArrowRight, CircleNotch, Key } from "@phosphor-icons/react";

import { FieldError, Hint } from "@/components/field";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardFooter, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Skeleton } from "@/components/ui/skeleton";
import { GithubPemField } from "./github-pem-field";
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
  const appIdRef = useRef<HTMLInputElement | null>(null);
  const slugRef = useRef<HTMLInputElement | null>(null);
  const pemRef = useRef<HTMLTextAreaElement | null>(null);

  const [touched, setTouched] = useState({ appId: false, slug: false, key: false });
  const [submitted, setSubmitted] = useState(false);

  const trimmedAppId = appId.trim();
  const trimmedSlug = slug.trim();
  const missingKey = !configured && privateKey.trim() === "";

  const showAppIdError = (touched.appId || submitted) && !validAppId;
  const showSlugError = (touched.slug || submitted) && trimmedSlug === "";
  const showKeyError = touched.key || submitted;

  const handleSubmit = (event: React.FormEvent) => {
    event.preventDefault();
    if (saving) return;
    if (!ready) {
      setSubmitted(true);
      const target = !validAppId
        ? appIdRef.current
        : trimmedSlug === ""
          ? slugRef.current
          : hasPemWarning || missingKey
            ? pemRef.current
            : null;
      if (target) {
        requestAnimationFrame(() => target.focus());
      }
      return;
    }
    onSave();
  };

  return (
    <div className="grid min-w-0 grid-cols-1 items-start gap-5 lg:grid-cols-[minmax(0,1fr)_20rem]">
      <Card className="min-w-0 overflow-hidden">
        <CardHeader>
          <div className="flex items-center gap-2">
            <Key aria-hidden="true" className="size-4 text-muted" />
            <CardTitle>{configured ? "App credentials" : "Step 1 of 2 — App & credentials"}</CardTitle>
          </div>
          {configured ? (
            <span className="inline-flex items-center gap-1.5 font-mono text-[12px] text-green">
              <span className="size-1.5 rounded-full bg-green" aria-hidden="true" />
              Configured
            </span>
          ) : null}
        </CardHeader>

        <CardContent className="p-0">
          {settingsPending ? (
            <div
              className="flex flex-col gap-4 p-4"
              role="status"
              aria-busy="true"
              aria-label="Loading credentials"
            >
              <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
                <Skeleton className="h-8 w-full" />
                <Skeleton className="h-8 w-full" />
              </div>
              <Skeleton className="h-14 w-full" />
              <Skeleton className="h-8 w-full" />
            </div>
          ) : loadError ? (
            <div className="p-4">
              <FieldError>{loadError}</FieldError>
            </div>
          ) : (
            <form noValidate onSubmit={handleSubmit}>
              <div className="divide-y divide-border">
                {/* Block 1: App identity */}
                <div className="grid grid-cols-1 gap-4 p-4 sm:grid-cols-2">
                  <div className="flex flex-col gap-1.5">
                    <div className="flex items-center justify-between gap-2">
                      <Label htmlFor="github-app-id">App ID</Label>
                      <span className="font-mono text-[11px] text-faint">Required</span>
                    </div>
                    <Input
                      ref={appIdRef}
                      id="github-app-id"
                      value={appId}
                      inputMode="numeric"
                      autoComplete="off"
                      spellCheck={false}
                      autoCapitalize="none"
                      autoCorrect="off"
                      required
                      placeholder="123456"
                      aria-invalid={showAppIdError ? true : undefined}
                      aria-describedby="github-app-id-desc"
                      onBlur={() => setTouched((prev) => ({ ...prev, appId: true }))}
                      onChange={(event) => onAppId(event.target.value)}
                      className="font-mono aria-[invalid=true]:border-red"
                    />
                    {showAppIdError ? (
                      <FieldError id="github-app-id-desc">
                        {trimmedAppId === ""
                          ? "Enter your GitHub App ID."
                          : "App ID must be a positive whole number."}
                      </FieldError>
                    ) : (
                      <Hint id="github-app-id-desc">Found under About on your GitHub App settings page.</Hint>
                    )}
                  </div>

                  <div className="flex flex-col gap-1.5">
                    <div className="flex items-center justify-between gap-2">
                      <Label htmlFor="github-slug">App slug</Label>
                      <span className="font-mono text-[11px] text-faint">Required</span>
                    </div>
                    <Input
                      ref={slugRef}
                      id="github-slug"
                      value={slug}
                      autoComplete="off"
                      spellCheck={false}
                      autoCapitalize="none"
                      autoCorrect="off"
                      required
                      placeholder="platformd"
                      aria-invalid={showSlugError ? true : undefined}
                      aria-describedby="github-slug-desc"
                      onBlur={() => setTouched((prev) => ({ ...prev, slug: true }))}
                      onChange={(event) => onSlug(event.target.value)}
                      className="font-mono aria-[invalid=true]:border-red"
                    />
                    {showSlugError ? (
                      <FieldError id="github-slug-desc">
                        Enter the URL slug of your GitHub App (for example, platformd).
                      </FieldError>
                    ) : (
                      <Hint id="github-slug-desc">The URL identifier of your GitHub App.</Hint>
                    )}
                  </div>
                </div>

                {/* Block 2: Private key (.pem) */}
                <GithubPemField
                  configured={configured}
                  privateKey={privateKey}
                  showError={showKeyError}
                  hasPemWarning={hasPemWarning}
                  missingKeyError={missingKey}
                  textareaRef={pemRef}
                  onKey={onKey}
                  onBlur={() => setTouched((prev) => ({ ...prev, key: true }))}
                />

                {/* Block 3: Webhook secret */}
                <div className="flex flex-col gap-1.5 p-4">
                  <div className="flex items-center justify-between gap-2">
                    <Label htmlFor="github-webhook-secret">Webhook secret</Label>
                    <span
                      className={`font-mono text-[11px] ${
                        hasWebhookSecret ? "text-green" : "text-faint"
                      }`}
                    >
                      {hasWebhookSecret ? "Configured" : "Optional"}
                    </span>
                  </div>
                  <Input
                    id="github-webhook-secret"
                    type="password"
                    value={webhookSecret}
                    autoComplete="new-password"
                    spellCheck={false}
                    aria-describedby="github-webhook-secret-desc"
                    placeholder={
                      hasWebhookSecret
                        ? "Leave blank to keep current secret"
                        : "Shared webhook secret"
                    }
                    onChange={(event) => onWebhookSecret(event.target.value)}
                    className="font-mono"
                  />
                  <Hint id="github-webhook-secret-desc">
                    Verifies X-Hub-Signature-256 on incoming Push webhooks.
                  </Hint>
                </div>
              </div>

              <CardFooter className="justify-end">
                <Button type="submit" variant="primary" size="sm" disabled={saving}>
                  {saving ? (
                    <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
                  ) : null}
                  {saving ? "Saving…" : submitLabel}
                  {!saving && !configured ? <ArrowRight aria-hidden="true" /> : null}
                </Button>
              </CardFooter>
            </form>
          )}
        </CardContent>
      </Card>

      <GithubSetupGuide
        callbackUrl={callbackUrl}
        webhookUrl={webhookUrl}
        copiedCallback={copiedCallback}
        copiedWebhook={copiedWebhook}
        onCopyCallback={onCopyCallback}
        onCopyWebhook={onCopyWebhook}
      />
    </div>
  );
}
