import { useEffect, useRef, useState } from "react";
import { Link } from "@tanstack/react-router";
import { ArrowLeft, ShieldAlert } from "lucide-react";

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
import { EmptyState, PageActions, PageHead, PageSub } from "@/components/page";
import { Notice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";

export function GithubSettingsPage({ installationId }: { installationId?: string }) {
  const session = useSession();
  const settings = useGithubSettings();
  const installations = useGithubInstallations(settings.data?.configured ?? false);

  const save = useSaveGithubSettings();
  const attach = useAttachInstallation();

  const attached = useRef(false);
  const hydrated = useRef(false);

  const [step, setStep] = useState<WizardStep>(1);
  const [appId, setAppId] = useState("");
  const [slug, setSlug] = useState("");
  const [privateKey, setPrivateKey] = useState("");
  const [notice, setNotice] = useState<string | null>(null);
  const [chosen, setChosen] = useState<number | null>(null);
  const [copiedCallback, setCopiedCallback] = useState(false);

  const canAdminister = session.data?.role === "owner";
  const configured = settings.data?.configured ?? false;
  const installUrl = settings.data?.install_url ?? null;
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
        setNotice("GitHub installation connected successfully.");
      },
    });
  }, [installationId, configured, attach]);

  if (session.isPending) {
    return (
      <div className="flex flex-col gap-4">
        <Skeleton className="h-12 w-72" />
        <Skeleton className="h-14 w-full" />
        <Skeleton className="h-72 w-full" />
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
    setNotice(null);

    save.mutate(
      {
        app_id: parsedAppId,
        slug: trimmedSlug,
        ...(trimmedKey ? { private_key: privateKey } : {}),
      },
      {
        onSuccess: () => {
          setPrivateKey("");
          setNotice("GitHub App credentials saved.");
          setStep(currentInstallations.length > 0 ? 4 : 3);
        },
      },
    );
  };

  const callbackUrl = typeof window !== "undefined" ? `${window.location.origin}${window.location.pathname}` : "";

  const handleCopyCallback = async () => {
    if (!callbackUrl) return;
    try {
      await navigator.clipboard.writeText(callbackUrl);
      setCopiedCallback(true);
      setTimeout(() => setCopiedCallback(false), 1600);
    } catch {
      // Ignore clipboard failures in restricted contexts
    }
  };

  const chooseInstallation = (id: number) => {
    setNotice(null);
    attach.mutate(id, {
      onSuccess: () => {
        setChosen(id);
        setNotice("Connected the active GitHub installation.");
      },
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
      <PageHead>
        <div>
          <div className="mb-1 flex items-center gap-1.5 text-[12px] text-muted">
            <Link to="/admin/users" className="text-muted transition-colors hover:text-fg">
              Admin
            </Link>
            <span className="text-faint">/</span>
            <span className="text-fg-2">GitHub</span>
          </div>
          <h1>Connect GitHub</h1>
          <PageSub>
            Register a GitHub App and authorize platformd to read repository branches and commits when syncing projects.
          </PageSub>
        </div>

        {activeInstallation ? (
          <PageActions>
            <span className="inline-flex h-7 items-center gap-1.5 rounded-full border border-green/35 bg-green-soft px-2.5 font-mono text-[11.5px] font-medium text-fg">
              <span className="size-1.5 rounded-full bg-green" />
              {activeInstallation.account}
            </span>
          </PageActions>
        ) : null}
      </PageHead>

      <div aria-live="polite">
        {notice ? (
          <Notice tone="notice" onDismiss={() => setNotice(null)} className="mb-4">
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
            className="mb-4"
          >
            {failure}
          </Notice>
        ) : null}
      </div>

      <GithubWizardStepper
        step={step}
        completed={isStepCompleted}
        unlocked={isStepUnlocked}
        onSelect={setStep}
      />

      {step === 1 ? (
        <StepRegister
          callbackUrl={callbackUrl}
          copied={copiedCallback}
          onCopy={() => void handleCopyCallback()}
          onNext={() => setStep(2)}
        />
      ) : null}

      {step === 2 ? (
        <StepCredentials
          settingsPending={settings.isPending}
          loadError={settingsError}
          configured={configured}
          appId={appId}
          slug={slug}
          privateKey={privateKey}
          validAppId={validAppId}
          hasPemWarning={hasPemWarning}
          ready={ready}
          saving={save.isPending}
          onAppId={setAppId}
          onSlug={setSlug}
          onKey={setPrivateKey}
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
