import { useCallback, useEffect, useState } from "react";
import { LockSimple } from "@phosphor-icons/react";

import { ApiError } from "@/api/client";
import { useSession } from "@/api/hooks";
import {
  useSaveSettings,
  useSettings,
  useTriggerNixGc,
  type RuntimeSettings,
} from "@/api/settings";
import { Notice } from "@/components/notice";
import { EmptyState, PageHead, PageStack, PageSub, RetryEmpty } from "@/components/page";
import {
  AccessSection,
  BuildsSection,
  DomainSection,
  FleetSection,
  HostInfoSection,
  RetentionSection,
} from "@/components/settings/section-cards";
import { UnsavedBar } from "@/components/unsaved-bar";
import { Badge } from "@/components/ui/badge";
import { Skeleton } from "@/components/ui/skeleton";
import { useToast } from "@/components/ui/toast";
import { useUnsavedGuard } from "@/lib/use-unsaved-guard";

export function SettingsPage() {
  const session = useSession();
  const canAdminister = session.data?.can_administer ?? false;
  const query = useSettings();
  const save = useSaveSettings();
  const triggerGc = useTriggerNixGc();
  const toast = useToast();

  const [draft, setDraft] = useState<RuntimeSettings | null>(null);
  const [errors, setErrors] = useState<Record<string, string>>({});
  const [banner, setBanner] = useState<string | null>(null);

  const serverSettings = query.data?.settings ?? null;
  const host = query.data?.host ?? null;

  useEffect(() => {
    if (serverSettings && draft === null) {
      setDraft(serverSettings);
    }
  }, [serverSettings, draft]);

  const domainDirty =
    draft !== null &&
    serverSettings !== null &&
    (draft.dns.suffix !== serverSettings.dns.suffix ||
      draft.api.public_url !== serverSettings.api.public_url);
  const accessDirty =
    draft !== null &&
    serverSettings !== null &&
    (draft.api.allow_registration !== serverSettings.api.allow_registration ||
      draft.api.session_ttl_secs !== serverSettings.api.session_ttl_secs);
  const fleetDirty =
    draft !== null &&
    serverSettings !== null &&
    JSON.stringify(draft.fleet) !== JSON.stringify(serverSettings.fleet);
  const buildsDirty =
    draft !== null &&
    serverSettings !== null &&
    JSON.stringify(draft.projects) !== JSON.stringify(serverSettings.projects);
  const cleanupDirty =
    draft !== null &&
    serverSettings !== null &&
    JSON.stringify(draft.retention) !== JSON.stringify(serverSettings.retention);

  const dirtySectionCount = [
    domainDirty,
    accessDirty,
    fleetDirty,
    buildsDirty,
    cleanupDirty,
  ].filter(Boolean).length;

  const dirty =
    draft !== null && serverSettings !== null && JSON.stringify(draft) !== JSON.stringify(serverSettings);
  useUnsavedGuard(dirty);

  const readOnly = host !== null && !host.config_writable;
  const disabled = readOnly || save.isPending;
  const isMac = typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform);

  const handleDiscard = () => {
    if (serverSettings) setDraft(serverSettings);
    setErrors({});
    setBanner(null);
  };

  const handleSave = useCallback(async () => {
    if (!draft) return;
    setErrors({});
    setBanner(null);
    try {
      const result = await save.mutateAsync(draft);
      setDraft(result.settings);
      toast.success(
        result.reconcile_triggered
          ? "Settings saved and reconcile triggered."
          : "Settings saved and applied live.",
      );
    } catch (error) {
      if (error instanceof ApiError) {
        setErrors(error.fields);
        setBanner(error.message);
      } else {
        setBanner("Could not save settings.");
      }
    }
  }, [draft, save, toast]);

  useEffect(() => {
    if (!dirty || disabled) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "s") {
        event.preventDefault();
        void handleSave();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [dirty, disabled, handleSave]);

  const isForbidden =
    (session.data !== undefined && !canAdminister) ||
    (query.error instanceof ApiError && query.error.status === 403);

  if (isForbidden) {
    return (
      <PageStack>
        <PageHead>
          <div>
            <h1>Settings</h1>
            <PageSub>Node-wide operational settings for platformd.</PageSub>
          </div>
        </PageHead>
        <EmptyState
          icon={<LockSimple aria-hidden="true" className="size-6" />}
          title="Owner access required"
          hint="Only an owner can view or modify node settings."
        />
      </PageStack>
    );
  }

  const update = (fn: (prev: RuntimeSettings) => RuntimeSettings) => {
    setDraft((prev) => (prev ? fn(prev) : prev));
    setErrors({});
    setBanner(null);
  };

  const handleTriggerGc = async () => {
    try {
      await triggerGc.mutateAsync();
      toast.success("Nix GC queued.");
    } catch (error) {
      setBanner(error instanceof ApiError ? error.message : "Could not queue Nix GC.");
    }
  };

  const navSections = [
    { id: "settings-domain", label: "Domain", dirty: domainDirty },
    { id: "settings-access", label: "Access", dirty: accessDirty },
    { id: "settings-fleet", label: "Fleet", dirty: fleetDirty },
    { id: "settings-builds", label: "Builds", dirty: buildsDirty },
    { id: "settings-cleanup", label: "Cleanup", dirty: cleanupDirty },
    { id: "settings-host", label: "Host", dirty: false },
  ];

  return (
    <PageStack className={dirty && !readOnly ? "pb-24" : undefined}>
      <PageHead>
        <div>
          <div className="flex flex-wrap items-center gap-2">
            <h1>Settings</h1>
            {dirty ? <Badge variant="amber">Unsaved changes</Badge> : null}
          </div>
          <PageSub>
            Operational settings written directly to config.toml and applied live without restarting platformd.
          </PageSub>
        </div>
      </PageHead>

      <nav
        aria-label="Settings sections"
        className="sticky top-0 z-10 -mx-1 -my-2 flex flex-wrap items-center gap-1.5 bg-surface/95 px-1 py-2 backdrop-blur-sm"
      >
        {navSections.map((section) => (
          <a
            key={section.id}
            href={`#${section.id}`}
            className="inline-flex items-center gap-1.5 rounded-control border border-border bg-surface px-2.5 py-1 text-[12px] font-medium text-fg-2 no-underline transition-colors hover:border-border-strong hover:bg-surface-2/50 hover:text-fg hover:no-underline"
          >
            <span>{section.label}</span>
            {section.dirty ? (
              <span className="size-1.5 rounded-full bg-amber" aria-label="Unsaved changes" />
            ) : null}
          </a>
        ))}
      </nav>

      {readOnly ? (
        <Notice tone="notice">
          <code className="font-mono">{host.config_path}</code> is read-only to platformd. Settings are displayed for
          inspection only; update the file on the host to change them.
        </Notice>
      ) : null}

      {banner ? (
        <Notice tone="error" onDismiss={() => setBanner(null)}>
          {banner}
        </Notice>
      ) : null}

      {query.isPending || draft === null || !query.data ? (
        query.isError ? (
          <RetryEmpty
            message={query.error instanceof ApiError ? query.error.message : "Could not load settings."}
            onRetry={() => void query.refetch()}
          />
        ) : (
          <div className="flex flex-col gap-4">
            <Skeleton className="h-32 w-full rounded-card" />
            <Skeleton className="h-44 w-full rounded-card" />
            <Skeleton className="h-64 w-full rounded-card" />
          </div>
        )
      ) : (
        <div className="flex flex-col gap-4">
          <DomainSection
            draft={draft}
            errors={errors}
            disabled={disabled}
            dirty={domainDirty}
            update={update}
          />
          <AccessSection
            draft={draft}
            errors={errors}
            disabled={disabled}
            dirty={accessDirty}
            update={update}
          />
          <FleetSection
            draft={draft}
            errors={errors}
            disabled={disabled}
            dirty={fleetDirty}
            usage={query.data.usage}
            update={update}
          />
          <BuildsSection
            draft={draft}
            errors={errors}
            disabled={disabled}
            dirty={buildsDirty}
            update={update}
          />
          <RetentionSection
            draft={draft}
            errors={errors}
            disabled={disabled}
            dirty={cleanupDirty}
            nixGc={query.data.nix_gc}
            gcPending={triggerGc.isPending}
            onTriggerGc={() => void handleTriggerGc()}
            update={update}
          />
          <HostInfoSection host={query.data.host} />
        </div>
      )}

      {dirty && !readOnly ? (
        <UnsavedBar
          label={`Unsaved changes in ${dirtySectionCount} ${dirtySectionCount === 1 ? "section" : "sections"}`}
          hint="Writes to config.toml and applies live"
          isMac={isMac}
          pending={save.isPending}
          pendingLabel="Saving…"
          onDiscard={handleDiscard}
          onSave={() => void handleSave()}
        />
      ) : null}
    </PageStack>
  );
}
