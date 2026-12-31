import { useEffect, useRef, useState } from "react";
import { Link } from "@tanstack/react-router";
import { ArrowLeft, ShieldWarning } from "@phosphor-icons/react";

import { ApiError } from "@/api/client";
import {
  useAttachInstallation,
  useGithubInstallations,
  useGithubSettings,
  useSaveGithubSettings,
} from "@/api/project-hooks";
import { useSession } from "@/api/hooks";
import { GithubConnectedView } from "@/components/github/github-connected";
import { GithubCredentialsForm } from "@/components/github/github-credentials-form";
import { GithubInstallCard } from "@/components/github/github-install-card";
import { EmptyState, PageHead, PageStack, PageSub } from "@/components/page";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";
import { useToast } from "@/components/ui/toast";
import { errorMessage } from "@/lib/errors";

type ConnectedTab = "connection" | "credentials";
type SetupStep = 1 | 2;

export function GithubSettingsPage({ installationId }: { installationId?: string }) {
  const session = useSession();
  const canAdminister = session.data?.role === "owner";
  const settings = useGithubSettings(canAdminister);
  const installations = useGithubInstallations(canAdminister && (settings.data?.configured ?? false));

  const save = useSaveGithubSettings();
  const attach = useAttachInstallation();
  const toast = useToast();

  const attached = useRef(false);
  const hydrated = useRef(false);

  const [tab, setTab] = useState<ConnectedTab>("connection");
  const [setupStep, setSetupStep] = useState<SetupStep>(1);
  const [appId, setAppId] = useState("");
  const [slug, setSlug] = useState("");
  const [privateKey, setPrivateKey] = useState("");
  const [webhookSecret, setWebhookSecret] = useState("");
  const [chosen, setChosen] = useState<number | null>(null);
  const [copiedCallback, setCopiedCallback] = useState(false);
  const [copiedWebhook, setCopiedWebhook] = useState(false);
  const copyTimerRef = useRef<number | null>(null);

  useEffect(() => {
    return () => {
      if (copyTimerRef.current !== null) window.clearTimeout(copyTimerRef.current);
    };
  }, []);

  const configured = settings.data?.configured ?? false;
  const installUrl = settings.data?.install_url ?? null;
  const webhookUrl = settings.data?.webhook_url ?? null;
  const hasWebhookSecret = settings.data?.has_webhook_secret ?? false;
  const currentInstallations = installations.data?.installations ?? [];
  const activeInstallation = currentInstallations.find((item) => item.id === chosen) ?? null;
  const isConnected = configured && activeInstallation !== null;

  useEffect(() => {
    if (hydrated.current || !settings.data) return;
    hydrated.current = true;

    if (settings.data.app_id) setAppId(String(settings.data.app_id));
    if (settings.data.slug) setSlug(settings.data.slug);
    if (settings.data.installation_id) setChosen(settings.data.installation_id);

    const parsedIncomingId = installationId ? Number.parseInt(installationId, 10) : NaN;
    if (settings.data.configured || (Number.isSafeInteger(parsedIncomingId) && parsedIncomingId > 0)) {
      setSetupStep(2);
    } else {
      setSetupStep(1);
    }
  }, [settings.data, installationId]);

  useEffect(() => {
    if (attached.current || !installationId || !configured) return;

    const parsed = Number.parseInt(installationId, 10);
    if (!Number.isSafeInteger(parsed) || parsed <= 0) return;

    attached.current = true;
    setSetupStep(2);

    attach.mutate(parsed, {
      onSuccess: () => {
        setChosen(parsed);
        setTab("connection");
        toast.success("GitHub installation connected.");
      },
      onError: (error) => toast.error(errorMessage(error, "Could not connect the GitHub installation.")),
    });
  }, [installationId, configured, attach, toast]);

  if (session.isPending || (canAdminister && settings.isPending)) {
    return (
      <PageStack>
        <PageHead>
          <div>
            <h1>GitHub</h1>
            <PageSub>Manage your GitHub App connection and webhook settings.</PageSub>
          </div>
        </PageHead>
        <div className="flex flex-col gap-5" role="status" aria-busy="true" aria-label="Loading GitHub settings">
          <span className="sr-only">Loading GitHub settings</span>
          <div className="flex items-center gap-5 border-b border-border pb-2.5">
            <Skeleton className="h-4 w-20" />
            <Skeleton className="h-4 w-20" />
          </div>
          <div className="overflow-hidden rounded-card border border-border bg-surface">
            <div className="flex items-center justify-between gap-2 border-b border-border bg-surface-2/50 px-4 py-3">
              <div className="flex items-center gap-2">
                <Skeleton className="size-4" />
                <Skeleton className="h-3.5 w-32" />
              </div>
              <Skeleton className="h-5 w-20 rounded-full" />
            </div>
            <div className="grid grid-cols-1 gap-4 border-b border-border p-4 sm:grid-cols-2">
              <div className="flex flex-col gap-1.5">
                <Skeleton className="h-3 w-24" />
                <Skeleton className="h-8 w-full rounded-control" />
              </div>
              <div className="flex flex-col gap-1.5">
                <Skeleton className="h-3 w-28" />
                <Skeleton className="h-8 w-full rounded-control" />
              </div>
            </div>
            <div className="divide-y divide-border">
              {[0, 1].map((index) => (
                <div key={index} className="flex items-center justify-between gap-3 px-4 py-3">
                  <div className="flex items-center gap-2.5">
                    <Skeleton className="size-6 rounded-full" />
                    <Skeleton className="h-3.5 w-32" />
                  </div>
                  <Skeleton className="h-7 w-20 rounded-control" />
                </div>
              ))}
            </div>
          </div>
        </div>
      </PageStack>
    );
  }

  if (!canAdminister) {
    return (
      <EmptyState
        title="Owner role required"
        icon={<ShieldWarning aria-hidden="true" className="size-6" />}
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

  const settingsError = settings.isError
    ? settings.error instanceof ApiError
      ? settings.error.message
      : "Could not load GitHub settings."
    : null;

  const installationsError = installations.isError
    ? installations.error instanceof ApiError
      ? installations.error.message
      : "Could not retrieve GitHub installations."
    : null;

  const trimmedAppId = appId.trim();
  const trimmedSlug = slug.trim();
  const trimmedKey = privateKey.trim();

  const parsedAppId = Number(trimmedAppId);
  const validAppId = /^\d+$/.test(trimmedAppId) && Number.isSafeInteger(parsedAppId) && parsedAppId > 0;
  const hasPemWarning = trimmedKey !== "" && !trimmedKey.startsWith("-----BEGIN");
  const ready = validAppId && trimmedSlug !== "" && !hasPemWarning && (configured || trimmedKey !== "");

  const saveForm = () => {
    if (!ready || save.isPending) return;

    const trimmedSecret = webhookSecret.trim();
    save.mutate(
      {
        app_id: parsedAppId,
        slug: trimmedSlug,
        ...(trimmedKey ? { private_key: privateKey } : {}),
        ...(trimmedSecret ? { webhook_secret: trimmedSecret } : {}),
      },
      {
        onSuccess: () => {
          setPrivateKey("");
          setWebhookSecret("");
          toast.success("GitHub App credentials saved.");
          if (!isConnected) setSetupStep(2);
        },
        onError: (error) => toast.error(errorMessage(error, "Could not save GitHub App credentials.")),
      },
    );
  };

  const callbackUrl = typeof window !== "undefined" ? `${window.location.origin}${window.location.pathname}` : "";

  const copyText = async (value: string, kind: "callback" | "webhook") => {
    if (!value) return;
    try {
      await navigator.clipboard.writeText(value);
      if (kind === "callback") setCopiedCallback(true);
      else setCopiedWebhook(true);
      if (copyTimerRef.current !== null) window.clearTimeout(copyTimerRef.current);
      copyTimerRef.current = window.setTimeout(() => {
        setCopiedCallback(false);
        setCopiedWebhook(false);
      }, 1600);
    } catch {
      // Clipboard can be unavailable in restricted contexts.
    }
  };

  const chooseInstallation = (id: number) => {
    attach.mutate(id, {
      onSuccess: () => {
        setChosen(id);
        setTab("connection");
        toast.success("Connected the active GitHub installation.");
      },
      onError: (error) => toast.error(errorMessage(error, "Could not connect the GitHub installation.")),
    });
  };

  return (
    <PageStack>
      <PageHead>
        <div>
          <h1>GitHub</h1>
          <PageSub>
            {isConnected
              ? "Manage your GitHub App connection and webhook settings."
              : "Connect a GitHub App so platformd can sync repositories and receive Push webhooks."}
          </PageSub>
        </div>
      </PageHead>

      {isConnected ? (
        <>
          <div
            role="tablist"
            aria-label="GitHub sections"
            className="sheet-scroll flex flex-nowrap items-center gap-5 overflow-x-auto whitespace-nowrap border-b border-border"
          >
            {(
              [
                { id: "connection", label: "Connection" },
                { id: "credentials", label: "Credentials" },
              ] as const
            ).map((item) => {
              const active = tab === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  role="tab"
                  aria-selected={active}
                  onClick={() => setTab(item.id)}
                  className={`relative -mb-px inline-flex cursor-pointer items-center border-b-2 bg-transparent pb-2.5 text-[13px] font-medium transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-fg/35 ${
                    active ? "border-fg text-fg" : "border-transparent text-muted hover:text-fg"
                  }`}
                >
                  {item.label}
                </button>
              );
            })}
          </div>

          <div role="tabpanel">
            {tab === "connection" ? (
              <GithubConnectedView
                slug={trimmedSlug}
                installUrl={installUrl}
                webhookUrl={webhookUrl}
                hasWebhookSecret={hasWebhookSecret}
                copiedWebhook={copiedWebhook}
                onCopyWebhook={() => void copyText(webhookUrl ?? "", "webhook")}
                installations={currentInstallations}
                chosen={chosen}
                active={activeInstallation}
                fetching={installations.isFetching}
                error={installationsError}
                attachPending={attach.isPending}
                attachTarget={attach.variables}
                onRefresh={() => void installations.refetch()}
                onChoose={chooseInstallation}
              />
            ) : (
              <GithubCredentialsForm
                settingsPending={false}
                loadError={settingsError}
                configured={configured}
                hasWebhookSecret={hasWebhookSecret}
                appId={appId}
                slug={slug}
                privateKey={privateKey}
                webhookSecret={webhookSecret}
                validAppId={validAppId}
                hasPemWarning={hasPemWarning}
                ready={ready}
                saving={save.isPending}
                submitLabel="Save changes"
                callbackUrl={callbackUrl}
                webhookUrl={webhookUrl}
                copiedCallback={copiedCallback}
                copiedWebhook={copiedWebhook}
                onCopyCallback={() => void copyText(callbackUrl, "callback")}
                onCopyWebhook={() => void copyText(webhookUrl ?? "", "webhook")}
                onAppId={setAppId}
                onSlug={setSlug}
                onKey={setPrivateKey}
                onWebhookSecret={setWebhookSecret}
                onSave={saveForm}
              />
            )}
          </div>
        </>
      ) : (
        <>
          <div className="flex items-center gap-5 border-b border-border text-[13px] font-medium">
            <button
              type="button"
              onClick={() => setSetupStep(1)}
              className={`relative -mb-px cursor-pointer border-b-2 bg-transparent pb-2.5 transition-colors ${
                setupStep === 1 ? "border-fg text-fg" : "border-transparent text-muted hover:text-fg"
              }`}
            >
              1. App &amp; credentials
            </button>
            <button
              type="button"
              disabled={!configured}
              onClick={() => configured && setSetupStep(2)}
              className={`relative -mb-px cursor-pointer border-b-2 bg-transparent pb-2.5 transition-colors disabled:cursor-not-allowed disabled:opacity-40 ${
                setupStep === 2 ? "border-fg text-fg" : "border-transparent text-muted hover:text-fg"
              }`}
            >
              2. Install &amp; connect
            </button>
          </div>

          {setupStep === 1 ? (
            <GithubCredentialsForm
              settingsPending={false}
              loadError={settingsError}
              configured={configured}
              hasWebhookSecret={hasWebhookSecret}
              appId={appId}
              slug={slug}
              privateKey={privateKey}
              webhookSecret={webhookSecret}
              validAppId={validAppId}
              hasPemWarning={hasPemWarning}
              ready={ready}
              saving={save.isPending}
              submitLabel="Save & continue"
              callbackUrl={callbackUrl}
              webhookUrl={webhookUrl}
              copiedCallback={copiedCallback}
              copiedWebhook={copiedWebhook}
              onCopyCallback={() => void copyText(callbackUrl, "callback")}
              onCopyWebhook={() => void copyText(webhookUrl ?? "", "webhook")}
              onAppId={setAppId}
              onSlug={setSlug}
              onKey={setPrivateKey}
              onWebhookSecret={setWebhookSecret}
              onSave={saveForm}
            />
          ) : (
            <GithubInstallCard
              slug={trimmedSlug}
              installUrl={installUrl}
              installations={currentInstallations}
              chosen={chosen}
              pending={installations.isPending}
              fetching={installations.isFetching}
              error={installationsError}
              attachPending={attach.isPending}
              attachTarget={attach.variables}
              onRefresh={() => void installations.refetch()}
              onChoose={chooseInstallation}
              onBack={() => setSetupStep(1)}
            />
          )}
        </>
      )}
    </PageStack>
  );
}
