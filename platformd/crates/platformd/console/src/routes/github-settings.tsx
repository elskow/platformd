import { useEffect, useRef, useState } from "react";
import { Link } from "@tanstack/react-router";
import { ArrowLeft, Check, ExternalLink, LoaderCircle, ShieldAlert, TriangleAlert } from "lucide-react";

import { ApiError } from "@/api/client";
import {
  useAttachInstallation,
  useGithubInstallations,
  useGithubSettings,
  useSaveGithubSettings,
} from "@/api/project-hooks";
import { useSession } from "@/api/hooks";
import { EmptyState, PageActions, PageHead, PageSub } from "@/components/page";
import { Notice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Skeleton } from "@/components/ui/skeleton";
import { Textarea } from "@/components/ui/textarea";

export function GithubSettingsPage({ installationId }: { installationId?: string }) {
  const session = useSession();
  const settings = useGithubSettings();
  const installations = useGithubInstallations(settings.data?.configured ?? false);
  const save = useSaveGithubSettings();
  const attach = useAttachInstallation();
  const attached = useRef(false);

  const [appId, setAppId] = useState("");
  const [slug, setSlug] = useState("");
  const [privateKey, setPrivateKey] = useState("");
  const [notice, setNotice] = useState<string | null>(null);
  const [chosen, setChosen] = useState<number | null>(null);
  const hydrated = useRef(false);

  const canAdminister = session.data?.role === "owner";

  useEffect(() => {
    if (hydrated.current || !settings.data) return;
    hydrated.current = true;
    if (settings.data.app_id) setAppId(String(settings.data.app_id));
    if (settings.data.slug) setSlug(settings.data.slug);
    if (settings.data.installation_id) setChosen(settings.data.installation_id);
  }, [settings.data]);

  useEffect(() => {
    if (attached.current || !installationId || !settings.data?.configured) return;
    const parsed = Number.parseInt(installationId, 10);
    if (!Number.isSafeInteger(parsed) || parsed <= 0) return;
    attached.current = true;
    attach.mutate(parsed, {
      onSuccess: () => {
        setChosen(parsed);
        setNotice(`Installation #${parsed} saved.`);
      },
    });
  }, [installationId, settings.data?.configured, attach]);

  if (session.isPending) {
    return (
      <div className="flex flex-col gap-4">
        <Skeleton className="h-9 w-64" />
        <Skeleton className="h-48 w-full" />
      </div>
    );
  }

  if (!canAdminister) {
    return (
      <EmptyState
        title="Owner role required"
        icon={<ShieldAlert aria-hidden="true" className="size-6" />}
        hint="GitHub App credentials are managed by the platform owner."
        action={
          <Button asChild>
            <Link to="/admin/users">
              <ArrowLeft aria-hidden="true" />
              Back to admin
            </Link>
          </Button>
        }
      />
    );
  }

  const failure =
    (save.error instanceof ApiError && save.error.message) ||
    (attach.error instanceof ApiError && attach.error.message) ||
    null;

  const installUrl = settings.data?.install_url ?? null;
  const configured = settings.data?.configured ?? false;
  const ready =
    Number.isSafeInteger(Number(appId)) &&
    Number(appId) > 0 &&
    slug.trim() !== "" &&
    (configured || privateKey.trim() !== "");

  const saveForm = () => {
    if (!ready || save.isPending) return;
    save.mutate(
      {
        app_id: Number(appId),
        slug: slug.trim(),
        ...(privateKey.trim() ? { private_key: privateKey } : {}),
      },
      {
        onSuccess: () => {
          setPrivateKey("");
          setNotice("Saved GitHub App settings.");
        },
      },
    );
  };

  return (
    <div className="flex min-w-0 w-full flex-col gap-5 sm:gap-6">
      <PageHead>
        <div className="min-w-0">
          <h1>GitHub</h1>
          <PageSub>App credentials let platformd read repository branches and commits for connected projects.</PageSub>
        </div>
        <PageActions>
          {installUrl ? (
            <Button variant="primary" asChild>
              <a href={installUrl} target="_blank" rel="noreferrer">
                <ExternalLink aria-hidden="true" />
                Install GitHub App
              </a>
            </Button>
          ) : null}
        </PageActions>
      </PageHead>

      <div id="toasts" aria-live="polite" className="flex flex-col gap-2">
        {notice ? (
          <Notice tone="notice" onDismiss={() => setNotice(null)}>
            {notice}
          </Notice>
        ) : null}
        {failure ? (
          <Notice
            tone="error"
            onDismiss={() => {
              save.reset();
              attach.reset();
            }}
          >
            {failure}
          </Notice>
        ) : null}
      </div>

      <Card>
        <CardHeader>
          <CardTitle>App credentials</CardTitle>
          <span className="font-mono text-[11px] text-muted">
            {settings.data?.configured ? `app #${settings.data.app_id ?? "?"}` : "not configured"}
          </span>
        </CardHeader>
        <CardContent className="pt-3">
          {settings.isPending ? (
            <Skeleton className="h-24 w-full" />
          ) : settings.isError ? (
            <p role="alert" className="m-0 text-[12px] text-red">
              {settings.error instanceof ApiError ? settings.error.message : "Could not load GitHub settings."}
            </p>
          ) : (
            <form
              className="flex flex-col gap-3"
              onSubmit={(event) => {
                event.preventDefault();
                saveForm();
              }}
            >
              <div className="grid gap-3 sm:grid-cols-2">
                <div className="flex min-w-0 flex-col gap-1">
                  <Label htmlFor="github-app-id">App ID</Label>
                  <Input
                    id="github-app-id"
                    value={appId}
                    inputMode="numeric"
                    autoComplete="off"
                    placeholder={settings.data?.app_id ? String(settings.data.app_id) : "123456"}
                    onChange={(event) => setAppId(event.target.value)}
                    className="h-8 bg-bg font-mono"
                  />
                </div>
                <div className="flex min-w-0 flex-col gap-1">
                  <Label htmlFor="github-slug">Slug</Label>
                  <Input
                    id="github-slug"
                    value={slug}
                    autoComplete="off"
                    spellCheck={false}
                    placeholder={settings.data?.slug ?? "platformd"}
                    onChange={(event) => setSlug(event.target.value)}
                    className="h-8 bg-bg font-mono"
                  />
                </div>
              </div>

              <div className="flex min-w-0 flex-col gap-1">
                <Label htmlFor="github-private-key">
                  {configured ? "Private key (leave empty to keep existing)" : "Private key"}
                </Label>
                <Textarea
                  id="github-private-key"
                  value={privateKey}
                  autoComplete="off"
                  spellCheck={false}
                  rows={5}
                  placeholder={configured ? "Configured — paste a new key only when rotating" : "-----BEGIN RSA PRIVATE KEY-----"}
                  onChange={(event) => setPrivateKey(event.target.value)}
                  className="bg-bg font-mono text-[11.5px]"
                />
                <p className="m-0 text-[11.5px] text-muted">
                  PKCS#1 RSA key. It is written to disk with owner-only permissions and never returned by the API.
                </p>
              </div>

              <div className="flex items-center gap-2">
                <Button type="submit" variant="primary" size="sm" disabled={!ready || save.isPending}>
                  {save.isPending ? (
                    <LoaderCircle aria-hidden="true" className="motion-safe:animate-spin" />
                  ) : (
                    <Check aria-hidden="true" />
                  )}
                  {save.isPending ? "Saving…" : "Save"}
                </Button>
                {settings.data?.configured ? (
                  <span className="text-[11.5px] text-muted">
                    Saved as <span className="font-mono">{settings.data.slug}</span>
                  </span>
                ) : null}
              </div>
            </form>
          )}
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Installations</CardTitle>
          <span className="font-mono text-[11px] text-muted">
            {installations.data?.installations.length ?? 0}
          </span>
        </CardHeader>
        <CardContent className="pt-3">
          {!settings.data?.configured ? (
            <p className="m-0 text-[12.5px] text-muted">Save the app credentials first, then install the app.</p>
          ) : installations.isPending ? (
            <p className="m-0 text-[12px] text-muted">Loading installations…</p>
          ) : installations.isError ? (
            <p role="alert" className="m-0 text-[12px] text-red">
              {installations.error instanceof ApiError
                ? installations.error.message
                : "Could not load installations."}
            </p>
          ) : (installations.data?.installations.length ?? 0) === 0 ? (
            <div className="flex flex-wrap items-center gap-2 text-[12.5px] text-muted">
              <span>The GitHub App is not installed on any account.</span>
              {installUrl ? (
                <Button size="sm" asChild>
                  <a href={installUrl} target="_blank" rel="noreferrer">
                    Install GitHub App
                  </a>
                </Button>
              ) : null}
            </div>
          ) : (
            <ul className="m-0 list-none divide-y divide-border p-0">
              {installations.data?.installations.map((installation) => (
                <li
                  key={installation.id}
                  className="flex min-w-0 flex-wrap items-center justify-between gap-2 py-2.5"
                >
                  <div className="min-w-0">
                    <div className="text-[12.5px] font-medium text-fg">{installation.account}</div>
                    <div className="font-mono text-[11px] text-muted">#{installation.id}</div>
                  </div>
                  <Button
                    type="button"
                    size="sm"
                    disabled={attach.isPending}
                    onClick={() =>
                      attach.mutate(installation.id, {
                        onSuccess: () => {
                          setChosen(installation.id);
                          setNotice(`Installation #${installation.id} saved.`);
                        },
                      })
                    }
                  >
                    {attach.isPending && attach.variables === installation.id ? (
                      <LoaderCircle aria-hidden="true" className="motion-safe:animate-spin" />
                    ) : chosen === installation.id ? (
                      <Check aria-hidden="true" />
                    ) : null}
                    Use this installation
                  </Button>
                </li>
              ))}
            </ul>
          )}
        </CardContent>
      </Card>

      <p className="m-0 text-[11.5px] text-muted">
        <TriangleAlert aria-hidden="true" className="mr-1 inline size-3.5 align-[-2px]" />
        Setting a new installation replaces the one used by new project syncs.
      </p>
    </div>
  );
}
