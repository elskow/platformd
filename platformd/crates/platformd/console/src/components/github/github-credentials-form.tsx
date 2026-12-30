import { useEffect, useRef, useState } from "react";
import {
  ArrowRight,
  CircleNotch,
  FileText,
  Key,
  LockSimple,
  UploadSimple,
} from "@phosphor-icons/react";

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
  const pemInputRef = useRef<HTMLInputElement | null>(null);
  const [editingKey, setEditingKey] = useState(false);
  const [uploadedName, setUploadedName] = useState<string | null>(null);
  const [dragging, setDragging] = useState(false);

  const trimmedAppId = appId.trim();

  useEffect(() => {
    if (privateKey === "") {
      setUploadedName(null);
      setEditingKey(false);
    }
  }, [privateKey]);

  const loadPemFile = async (file: File) => {
    const text = await file.text();
    const trimmed = text.trim();
    setUploadedName(file.name);
    setEditingKey(false);
    onKey(trimmed);
  };

  const handlePemFile = async (event: React.ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    event.target.value = "";
    if (!file) return;
    await loadPemFile(file);
  };

  const handleDrop = (event: React.DragEvent) => {
    event.preventDefault();
    setDragging(false);
    const file = event.dataTransfer.files?.[0];
    if (file) void loadPemFile(file);
  };

  const showStoredStrip = configured && !editingKey && privateKey === "";
  const showStagedStrip = privateKey !== "" && uploadedName !== null && !editingKey && !hasPemWarning;

  return (
    <div className="grid min-w-0 grid-cols-1 items-start gap-5 lg:grid-cols-[minmax(0,1fr)_20rem]">
      <Card className="min-w-0 overflow-hidden">
        <CardHeader>
          <div className="flex items-center gap-2">
            <Key aria-hidden="true" className="size-4 text-muted" />
            <CardTitle>{configured ? "App credentials" : "Step 1 of 2 — App & credentials"}</CardTitle>
          </div>
          {configured ? (
            <span className="inline-flex items-center gap-1.5 font-mono text-[11.5px] text-green">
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
            <form
              onSubmit={(event) => {
                event.preventDefault();
                onSave();
              }}
            >
              <div className="divide-y divide-border">
                {/* Block 1: App identity */}
                <div className="grid grid-cols-1 gap-4 p-4 sm:grid-cols-2">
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

                {/* Block 2: Private key (.pem) */}
                <div
                  className="flex flex-col gap-2.5 p-4"
                  onDragOver={(event) => {
                    event.preventDefault();
                    if (!dragging) setDragging(true);
                  }}
                  onDragLeave={() => setDragging(false)}
                  onDrop={handleDrop}
                >
                  <input
                    ref={pemInputRef}
                    type="file"
                    accept=".pem,.key,application/x-pem-file,text/plain"
                    className="sr-only"
                    onChange={(event) => void handlePemFile(event)}
                  />

                  {showStoredStrip ? (
                    <div
                      className={`flex flex-wrap items-center justify-between gap-2 rounded-control border px-3 py-2.5 transition-colors ${
                        dragging
                          ? "border-fg-2 bg-surface-2/60"
                          : "border-border bg-surface-2/30"
                      }`}
                    >
                      <div className="flex min-w-0 items-center gap-2.5">
                        <LockSimple aria-hidden="true" className="size-4 shrink-0 text-green" />
                        <div className="flex min-w-0 flex-wrap items-baseline gap-x-2">
                          <span className="text-[12.5px] font-medium text-fg">
                            Private key on disk
                          </span>
                          <span className="font-mono text-[11px] text-faint">
                            mode 0600 · never returned by API
                          </span>
                        </div>
                      </div>

                      <div className="flex shrink-0 items-center gap-1.5">
                        <Button
                          type="button"
                          variant="default"
                          size="xs"
                          onClick={() => pemInputRef.current?.click()}
                        >
                          <UploadSimple aria-hidden="true" />
                          Upload .pem
                        </Button>
                        <Button
                          type="button"
                          variant="ghost"
                          size="xs"
                          onClick={() => setEditingKey(true)}
                        >
                          Paste key
                        </Button>
                      </div>
                    </div>
                  ) : showStagedStrip ? (
                    <div className="flex flex-wrap items-center justify-between gap-2 rounded-control border border-green/35 bg-green/5 px-3 py-2.5">
                      <div className="flex min-w-0 items-center gap-2.5">
                        <FileText aria-hidden="true" className="size-4 shrink-0 text-green" />
                        <div className="flex min-w-0 flex-wrap items-baseline gap-x-2">
                          <span className="truncate font-mono text-[12px] font-medium text-fg">
                            {uploadedName}
                          </span>
                          <span className="text-[11.5px] text-green">ready to save</span>
                        </div>
                      </div>

                      <div className="flex shrink-0 items-center gap-1">
                        <Button
                          type="button"
                          variant="ghost"
                          size="xs"
                          onClick={() => setEditingKey(true)}
                        >
                          Edit
                        </Button>
                        <Button
                          type="button"
                          variant="ghost"
                          size="xs"
                          onClick={() => {
                            onKey("");
                            setUploadedName(null);
                          }}
                        >
                          Clear
                        </Button>
                      </div>
                    </div>
                  ) : (
                    <>
                      <div className="flex items-center justify-between gap-2">
                        <Label htmlFor="github-private-key">Private key (.pem)</Label>
                        <div className="flex items-center gap-1">
                          <Button
                            type="button"
                            variant="ghost"
                            size="xs"
                            onClick={() => pemInputRef.current?.click()}
                          >
                            <UploadSimple aria-hidden="true" />
                            <span>Upload .pem</span>
                          </Button>
                          {configured ? (
                            <Button
                              type="button"
                              variant="ghost"
                              size="xs"
                              onClick={() => {
                                onKey("");
                                setUploadedName(null);
                                setEditingKey(false);
                              }}
                            >
                              Cancel
                            </Button>
                          ) : null}
                        </div>
                      </div>

                      <Textarea
                        id="github-private-key"
                        value={privateKey}
                        autoComplete="off"
                        spellCheck={false}
                        rows={4}
                        aria-invalid={hasPemWarning ? true : undefined}
                        placeholder="-----BEGIN RSA PRIVATE KEY-----&#10;..."
                        onChange={(event) => {
                          setUploadedName(null);
                          onKey(event.target.value);
                        }}
                        className={`min-h-[6rem] resize-y font-mono text-[12px] leading-[1.55] aria-[invalid=true]:border-red ${
                          dragging ? "border-fg-2 bg-surface-2/40" : ""
                        }`}
                      />
                      {hasPemWarning ? (
                        <FieldError>
                          Expected a PEM-encoded key starting with{" "}
                          <code className="font-mono">-----BEGIN</code>.
                        </FieldError>
                      ) : (
                        <Hint>
                          Drop a .pem file here or paste its contents. Stored with mode 0600.
                        </Hint>
                      )}
                    </>
                  )}
                </div>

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
                    placeholder={
                      hasWebhookSecret
                        ? "Leave blank to keep current secret"
                        : "Shared webhook secret"
                    }
                    onChange={(event) => onWebhookSecret(event.target.value)}
                    className="font-mono"
                  />
                  <Hint>Verifies X-Hub-Signature-256 on incoming Push webhooks.</Hint>
                </div>
              </div>

              <CardFooter className="justify-end">
                <Button type="submit" variant="primary" size="sm" disabled={!ready || saving}>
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
