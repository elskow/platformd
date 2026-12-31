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
import { BrandingSection } from "@/components/settings/branding-card";
import { AccessSection, DomainSection } from "@/components/settings/section-cards";
import {
  BuildsSection,
  FleetSection,
  HostInfoSection,
  RetentionSection,
} from "@/components/settings/section-cards-fleet";
import { UnsavedBar } from "@/components/unsaved-bar";
import { Badge } from "@/components/ui/badge";
import { Skeleton } from "@/components/ui/skeleton";
import { useToast } from "@/components/ui/toast";
import { notifyBrandingUpdated } from "@/lib/branding";
import { useUnsavedGuard } from "@/lib/use-unsaved-guard";

type SettingsTab = "general" | "builds" | "cleanup" | "branding" | "host";

export function SettingsPage() {
  const session = useSession();
  const canAdminister = session.data?.can_administer ?? false;
  const query = useSettings();
  const save = useSaveSettings();
  const triggerGc = useTriggerNixGc();
  const toast = useToast();

  const [tab, setTab] = useState<SettingsTab>("general");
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
  const brandingDirty =
    draft !== null &&
    serverSettings !== null &&
    JSON.stringify(draft.branding) !== JSON.stringify(serverSettings.branding);

  const generalDirty = domainDirty || fleetDirty || accessDirty;

  const dirtySectionCount = [
    domainDirty,
    accessDirty,
    fleetDirty,
    buildsDirty,
    cleanupDirty,
    brandingDirty,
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
      notifyBrandingUpdated();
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

  const tabs: { id: SettingsTab; label: string; dirty: boolean }[] = [
    { id: "general", label: "General", dirty: generalDirty },
    { id: "builds", label: "Builds", dirty: buildsDirty },
    { id: "cleanup", label: "Cleanup", dirty: cleanupDirty },
    { id: "branding", label: "Branding", dirty: brandingDirty },
    { id: "host", label: "Host", dirty: false },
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
            Written to config.toml and applied live without restarting platformd.
          </PageSub>
        </div>
      </PageHead>

      <div
        role="tablist"
        aria-label="Settings sections"
        className="sheet-scroll flex flex-nowrap items-center gap-5 overflow-x-auto whitespace-nowrap border-b border-border"
      >
        {tabs.map((item) => {
          const active = tab === item.id;
          return (
            <button
              key={item.id}
              type="button"
              role="tab"
              aria-selected={active}
              onClick={() => setTab(item.id)}
              className={`relative -mb-px inline-flex cursor-pointer items-center gap-1.5 border-b-2 bg-transparent pb-2.5 text-[13px] font-medium transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-fg/35 ${
                active
                  ? "border-fg text-fg"
                  : "border-transparent text-muted hover:text-fg"
              }`}
            >
              <span>{item.label}</span>
              {item.dirty ? (
                <span className="size-1.5 rounded-full bg-amber" aria-label="Unsaved changes" />
              ) : null}
            </button>
          );
        })}
      </div>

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
          <div className="flex flex-col gap-4" role="status" aria-busy="true" aria-label="Loading settings">
            <span className="sr-only">Loading settings</span>
            <div className="overflow-hidden rounded-card border border-border bg-surface">
              <div className="border-b border-border bg-surface-2/50 px-4 py-3">
                <Skeleton className="h-3.5 w-36" />
              </div>
              <div className="grid grid-cols-1 gap-4 p-4 sm:grid-cols-2">
                <div className="flex flex-col gap-1.5">
                  <Skeleton className="h-3 w-20" />
                  <Skeleton className="h-8 w-full rounded-control" />
                  <Skeleton className="h-3 w-44 max-w-full" />
                </div>
                <div className="flex flex-col gap-1.5">
                  <Skeleton className="h-3 w-20" />
                  <Skeleton className="h-8 w-full rounded-control" />
                  <Skeleton className="h-3 w-36 max-w-full" />
                </div>
              </div>
            </div>

            <div className="overflow-hidden rounded-card border border-border bg-surface">
              <div className="border-b border-border bg-surface-2/50 px-4 py-3">
                <Skeleton className="h-3.5 w-32" />
              </div>
              <div className="flex flex-col gap-4 p-4">
                <div className="flex items-start gap-2.5">
                  <Skeleton className="mt-0.5 size-4 shrink-0 rounded-code" />
                  <div className="flex flex-col gap-1.5">
                    <Skeleton className="h-3.5 w-44" />
                    <Skeleton className="h-3 w-64 max-w-full" />
                  </div>
                </div>
                <div className="flex flex-col gap-1.5">
                  <div className="flex items-center justify-between gap-2">
                    <Skeleton className="h-3 w-32" />
                    <div className="flex items-center gap-1.5">
                      <Skeleton className="h-5 w-8 rounded-code" />
                      <Skeleton className="h-5 w-16 rounded-code" />
                      <Skeleton className="h-5 w-10 rounded-code" />
                    </div>
                  </div>
                  <Skeleton className="h-8 w-full max-w-xs rounded-control" />
                </div>
              </div>
            </div>

            <div className="overflow-hidden rounded-card border border-border bg-surface">
              <div className="border-b border-border bg-surface-2/50 px-4 py-3">
                <Skeleton className="h-3.5 w-40" />
              </div>
              <div className="grid grid-cols-1 gap-4 p-4 sm:grid-cols-3">
                {[0, 1, 2].map((index) => (
                  <div key={index} className="flex flex-col gap-1.5">
                    <Skeleton className="h-3 w-24" />
                    <Skeleton className="h-8 w-full rounded-control" />
                  </div>
                ))}
              </div>
            </div>
          </div>
        )
      ) : (
        <div className="flex flex-col gap-4" role="tabpanel">
          {tab === "general" ? (
            <>
              <DomainSection
                draft={draft}
                errors={errors}
                disabled={disabled}
                dirty={domainDirty}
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
              <AccessSection
                draft={draft}
                errors={errors}
                disabled={disabled}
                dirty={accessDirty}
                update={update}
              />
            </>
          ) : null}

          {tab === "builds" ? (
            <BuildsSection
              draft={draft}
              errors={errors}
              disabled={disabled}
              dirty={buildsDirty}
              update={update}
            />
          ) : null}

          {tab === "cleanup" ? (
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
          ) : null}

          {tab === "branding" ? (
            <BrandingSection
              draft={draft}
              errors={errors}
              disabled={disabled}
              dirty={brandingDirty}
              detectedPages={query.data.host.branding_pages ?? []}
              update={update}
              onAssetChanged={(kind, path) => {
                update((prev) => ({
                  ...prev,
                  branding: {
                    ...prev.branding,
                    [kind === "logo" ? "logo_path" : "favicon_path"]: path,
                  },
                }));
                void query.refetch();
              }}
            />
          ) : null}

          {tab === "host" ? <HostInfoSection host={query.data.host} /> : null}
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
