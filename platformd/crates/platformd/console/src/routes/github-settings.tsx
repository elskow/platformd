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
import { GithubWizardStepper } from "@/components/github/wizard-stepper";
import { StepConnect } from "@/components/github/step-connect";
import { StepCredentials } from "@/components/github/step-credentials";
import { StepInstall } from "@/components/github/step-install";
import { StepRegister } from "@/components/github/step-register";
import type { WizardStep } from "@/components/github/types";
import { EmptyState, PageActions, PageBreadcrumb, PageHead, PageSub } from "@/components/page";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";
import { useToast } from "@/components/ui/toast";
import { errorMessage } from "@/lib/errors";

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

  const [step, setStep] = useState<WizardStep>(1);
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

  useEffect(() => {
    if (hydrated.current || !settings.data) return;
    hydrated.current = true;

    if (settings.data.app_id) {
      setAppId(String(settings.data.app_id));
    }
    if (settings.data.slug) {
      setSlug(settings.data.slug);
    }
    if (settings.data.installation_id) {
      setChosen(settings.data.installation_id);
    }

    const parsedIncomingId = installationId ? Number.parseInt(installationId, 10) : NaN;
    if (Number.isSafeInteger(parsedIncomingId) && parsedIncomingId > 0) {
      setStep(4);
    } else if (settings.data.configured && settings.data.installation_id) {
      setStep(4);
    } else if (settings.data.configured) {
      setStep(3);
    } else {
      setStep(1);
    }
  }, [settings.data, installationId]);

  useEffect(() => {
    if (attached.current || !installationId || !configured) return;

    const parsed = Number.parseInt(installationId, 10);
    if (!Number.isSafeInteger(parsed) || parsed <= 0) return;

    attached.current = true;
    setStep(4);

    attach.mutate(parsed, {
      onSuccess: () => {
        setChosen(parsed);
        toast.success("GitHub installation connected successfully.");
      },
      onError: (error) => toast.error(errorMessage(error, "Could not connect the GitHub installation.")),
    });
  }, [installationId, configured, attach]);

  if (session.isPending) {
    return (
      <div className="pb-12" role="status" aria-busy="true" aria-label="Loading GitHub settings">
        <span className="sr-only">Loading GitHub settings</span>
        <PageHead className="mb-6">
          <div>
            <PageBreadcrumb items={[{ label: "Admin", to: "/admin/users" }, { label: "GitHub" }]} />
            <h1>Connect GitHub</h1>
            <PageSub>
              Register a GitHub App and authorize platformd to read repository branches and commits when syncing
              projects.
            </PageSub>
          </div>
          <PageActions>
            <Skeleton className="h-7 w-28" />
          </PageActions>
        </PageHead>
        <div className="flex flex-col gap-4">
          <div className="flex flex-wrap items-center gap-3 border-b border-border pb-4">
            <Skeleton className="h-5 w-24" />
            <Skeleton className="h-5 w-24" />
            <Skeleton className="h-5 w-24" />
            <Skeleton className="h-5 w-24" />
          </div>
          <div className="overflow-hidden rounded-card border border-border bg-surface">
            <div className="border-b border-border bg-surface-2/50 px-4 py-3">
              <Skeleton className="h-4 w-44" />
            </div>
            <div className="grid gap-4 p-4 sm:grid-cols-2">
              <Skeleton className="h-8 w-full" />
              <Skeleton className="h-8 w-full" />
              <Skeleton className="h-28 w-full sm:col-span-2" />
            </div>
            <div className="flex justify-end border-t border-border bg-surface-2/30 px-4 py-3">
              <Skeleton className="h-8 w-24" />
            </div>
          </div>
        </div>
      </div>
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
          setStep(currentInstallations.length > 0 ? 4 : 3);
        },
        onError: (error) => toast.error(errorMessage(error, "Could not save GitHub App credentials.")),
      },
    );
  };

  const callbackUrl = typeof window !== "undefined" ? `${window.location.origin}${window.location.pathname}` : "";

  const handleCopyCallback = async () => {
    if (!callbackUrl) return;
    try {
      await navigator.clipboard.writeText(callbackUrl);
      setCopiedCallback(true);
      if (copyTimerRef.current !== null) window.clearTimeout(copyTimerRef.current);
      copyTimerRef.current = window.setTimeout(() => setCopiedCallback(false), 1600);
    } catch {
      // Ignore clipboard failures in restricted contexts
    }
  };

  const handleCopyWebhook = async () => {
    if (!webhookUrl) return;
    try {
      await navigator.clipboard.writeText(webhookUrl);
      setCopiedWebhook(true);
      if (copyTimerRef.current !== null) window.clearTimeout(copyTimerRef.current);
      copyTimerRef.current = window.setTimeout(() => setCopiedWebhook(false), 1600);
    } catch {
      // Ignore clipboard failures in restricted contexts
    }
  };

  const chooseInstallation = (id: number) => {
    attach.mutate(id, {
      onSuccess: () => {
        setChosen(id);
        toast.success("Connected the active GitHub installation.");
      },
      onError: (error) => toast.error(errorMessage(error, "Could not connect the GitHub installation.")),
    });
  };

  const activeInstallation = currentInstallations.find((item) => item.id === chosen) ?? null;

  const isStepCompleted = (id: WizardStep): boolean => {
    if (id === 1) return configured || step > 1;
    if (id === 2) return configured;
    if (id === 3) return configured && currentInstallations.length > 0;
    if (id === 4) return configured && chosen !== null;
    return false;
  };

  const isStepUnlocked = (id: WizardStep): boolean => {
    if (id === 1 || id === 2) return true;
    return configured;
  };

  return (
    <div className="pb-12">
      <PageHead className="mb-6">
        <div>
          <PageBreadcrumb items={[{ label: "Admin", to: "/admin/users" }, { label: "GitHub" }]} />
          <h1>Connect GitHub</h1>
          <PageSub>
            Register a GitHub App and authorize platformd to read repository branches and commits when syncing projects.
          </PageSub>
        </div>

        {activeInstallation ? (
          <PageActions>
            <Badge variant="green" className="h-7 px-2.5 font-mono text-[11px]">
              <span className="size-1.5 rounded-full bg-current" />
              {activeInstallation.account}
            </Badge>
          </PageActions>
        ) : null}
      </PageHead>

      <GithubWizardStepper
        step={step}
        completed={isStepCompleted}
        unlocked={isStepUnlocked}
        onSelect={setStep}
      />

      {step === 1 ? (
        <StepRegister
          callbackUrl={callbackUrl}
          webhookUrl={webhookUrl}
          copied={copiedCallback}
          copiedWebhook={copiedWebhook}
          onCopy={() => void handleCopyCallback()}
          onCopyWebhook={() => void handleCopyWebhook()}
          onNext={() => setStep(2)}
        />
      ) : null}

      {step === 2 ? (
        <StepCredentials
          settingsPending={settings.isPending}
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
          onAppId={setAppId}
          onSlug={setSlug}
          onKey={setPrivateKey}
          onWebhookSecret={setWebhookSecret}
          onSave={saveForm}
          onBack={() => setStep(1)}
        />
      ) : null}

      {step === 3 ? (
        <StepInstall
          slug={trimmedSlug}
          installUrl={installUrl}
          fetching={installations.isFetching}
          error={installationsError}
          accounts={currentInstallations.map((item) => item.account)}
          onRefresh={() => void installations.refetch()}
          onNext={() => setStep(4)}
          onBack={() => setStep(2)}
        />
      ) : null}

      {step === 4 ? (
        <StepConnect
          pending={installations.isPending}
          error={installationsError}
          installations={currentInstallations}
          chosen={chosen}
          active={activeInstallation}
          attachPending={attach.isPending}
          attachTarget={attach.variables}
          installUrl={installUrl}
          onChoose={chooseInstallation}
          onBack={() => setStep(3)}
        />
      ) : null}
    </div>
  );
}
