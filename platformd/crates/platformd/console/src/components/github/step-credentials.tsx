import { useRef } from "react";
import { ArrowLeft, ArrowRight, Check, CircleNotch, FileLock, Key, ShieldCheck, UploadSimple } from "@phosphor-icons/react";

import { FieldError, Hint } from "@/components/field";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Skeleton } from "@/components/ui/skeleton";
import { Textarea } from "@/components/ui/textarea";

export function StepCredentials({
  settingsPending,
  loadError,
  configured,
  appId,
  slug,
  privateKey,
  validAppId,
  hasPemWarning,
  ready,
  saving,
  onAppId,
  onSlug,
  onKey,
  onSave,
  onBack,
}: {
  settingsPending: boolean;
  loadError: string | null;
  configured: boolean;
  appId: string;
  slug: string;
  privateKey: string;
  validAppId: boolean;
  hasPemWarning: boolean;
  ready: boolean;
  saving: boolean;
  onAppId: (value: string) => void;
  onSlug: (value: string) => void;
  onKey: (value: string) => void;
  onSave: () => void;
  onBack: () => void;
}) {
  const pemInputRef = useRef<HTMLInputElement | null>(null);

  const trimmedAppId = appId.trim();
  const trimmedSlug = slug.trim();

  const handlePemFile = async (event: React.ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    event.target.value = "";
    if (!file) return;
    const text = await file.text();
    onKey(text.trim());
  };

  return (
    <Card className="overflow-hidden">
      <CardContent className="p-0">
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2/35 px-4 py-3">
          <div className="flex items-center gap-2">
            <Key aria-hidden="true" className="size-4 text-muted" />
            <span className="text-[13px] font-semibold text-fg">Step 2 of 4 - Enter App Credentials</span>
          </div>
          {configured ? (
            <span className="inline-flex h-5 items-center gap-1.5 rounded-full border border-green/35 bg-green-soft px-2 text-[11px] font-medium text-fg">
              <span className="size-1.5 rounded-full bg-green" />
              Saved
            </span>
          ) : null}
        </div>

        {settingsPending ? (
          <div
            className="flex flex-col gap-4 p-4"
            role="status"
            aria-busy="true"
            aria-label="Loading GitHub app credentials"
          >
            <span className="sr-only">Loading GitHub app credentials</span>
            <div className="grid grid-cols-1 gap-x-5 gap-y-4 sm:grid-cols-2">
              {[0, 1].map((index) => (
                <div key={index} className="flex flex-col gap-1.5">
                  <Skeleton className="h-5 w-20" />
                  <Skeleton className="h-8 w-full" />
                  <Skeleton className="h-3 w-48" />
                </div>
              ))}
            </div>
            <div className="flex flex-col gap-1.5">
              <Skeleton className="h-5 w-24" />
              <Skeleton className="h-28 w-full" />
              <Skeleton className="h-3 w-64 max-w-full" />
            </div>
            <div className="flex justify-end gap-2">
              <Skeleton className="h-7 w-20" />
              <Skeleton className="h-7 w-28" />
            </div>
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
              <div className="grid grid-cols-1 gap-x-5 gap-y-4 sm:grid-cols-2">
                <div className="flex flex-col gap-1.5">
                  <div className="flex h-5 items-center justify-between gap-2">
                    <Label htmlFor="github-app-id">App ID</Label>
                    <span className="font-mono text-[11px] text-muted">Numeric</span>
                  </div>
                  <Input
                    id="github-app-id"
                    value={appId}
                    inputMode="numeric"
                    autoComplete="off"
                    placeholder="123456"
                    aria-invalid={trimmedAppId !== "" && !validAppId ? true : undefined}
                    onChange={(event) => onAppId(event.target.value)}
                    className="h-8 bg-bg font-mono text-[12.5px] aria-[invalid=true]:border-red"
                  />
                  {trimmedAppId !== "" && !validAppId ? (
                    <FieldError>App ID must be a positive integer.</FieldError>
                  ) : (
                    <Hint>Found under About on your GitHub App settings page.</Hint>
                  )}
                </div>

                <div className="flex flex-col gap-1.5">
                  <div className="flex h-5 items-center justify-between gap-2">
                    <Label htmlFor="github-slug">App slug</Label>
                    {trimmedSlug ? (
                      <span className="truncate font-mono text-[11px] text-muted">github.com/apps/{trimmedSlug}</span>
                    ) : null}
                  </div>
                  <Input
                    id="github-slug"
                    value={slug}
                    autoComplete="off"
                    spellCheck={false}
                    placeholder="platformd"
                    onChange={(event) => onSlug(event.target.value)}
                    className="h-8 bg-bg font-mono text-[12.5px]"
                  />
                  <Hint>The URL identifier of your GitHub App.</Hint>
                </div>
              </div>

              <div className="flex flex-col gap-1.5">
                <div className="flex h-6 items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <Label htmlFor="github-private-key">Private key (.pem)</Label>
                    {configured ? (
                      <span className="inline-flex h-5 items-center gap-1 rounded border border-green/35 bg-green-soft px-1.5 font-mono text-[10.5px] font-medium text-fg">
                        <FileLock aria-hidden="true" className="size-3 text-green" />
                        Key on disk
                      </span>
                    ) : null}
                  </div>

                  <div>
                    <input
                      ref={pemInputRef}
                      type="file"
                      accept=".pem,.key,application/x-pem-file,text/plain"
                      className="sr-only"
                      onChange={(event) => void handlePemFile(event)}
                    />
                    <button
                      type="button"
                      onClick={() => pemInputRef.current?.click()}
                      className="inline-flex h-6.5 items-center gap-1.5 rounded border border-border bg-surface px-2.5 text-[11.5px] font-medium text-fg-2 transition-colors hover:border-border-strong hover:bg-surface-2 hover:text-fg"
                    >
                      <UploadSimple aria-hidden="true" className="size-3 text-muted" />
                      <span>UploadSimple .pem file</span>
                    </button>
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
                      ? "Leave blank to keep your existing key, or paste / upload a new .pem file to rotate it."
                      : "-----BEGIN RSA PRIVATE KEY-----\nMIIEpAIBAAKCAQEA...\n-----END RSA PRIVATE KEY-----"
                  }
                  onChange={(event) => onKey(event.target.value)}
                  className="min-h-[6.5rem] resize-y bg-bg font-mono text-[12px] leading-[1.55] aria-[invalid=true]:border-red"
                />

                {hasPemWarning ? (
                  <FieldError>
                    Expected a PEM-encoded key starting with{" "}
                    <code className="font-mono">-----BEGIN RSA PRIVATE KEY-----</code>.
                  </FieldError>
                ) : null}

                <div className="flex items-center gap-2 rounded-control border border-border bg-surface-2/40 px-3 py-2 text-[12px] text-fg-2">
                  <ShieldCheck aria-hidden="true" className="size-3.5 shrink-0 text-muted" />
                  <span>Stored on disk with owner-only permissions (0600) and never returned by the API.</span>
                </div>
              </div>
            </div>

            <div className="flex flex-wrap items-center justify-between gap-3 border-t border-border bg-surface-2/30 px-4 py-3">
              <Button type="button" variant="ghost" size="sm" onClick={onBack}>
                <ArrowLeft aria-hidden="true" />
                Back to guide
              </Button>

              <Button type="submit" variant="primary" size="sm" disabled={!ready || saving}>
                {saving ? (
                  <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
                ) : (
                  <Check aria-hidden="true" />
                )}
                {saving ? "Saving…" : "Save & continue"}
                {!saving ? <ArrowRight aria-hidden="true" /> : null}
              </Button>
            </div>
          </form>
        )}
      </CardContent>
    </Card>
  );
}
