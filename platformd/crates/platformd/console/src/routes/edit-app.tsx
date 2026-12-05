import { Link } from "@tanstack/react-router";
import { useCallback, useEffect, useMemo, useState } from "react";
import { ArrowLeft, Check, KeyRound, LoaderCircle, RotateCcw } from "lucide-react";

import { api, ApiError } from "../api/client";
import type { AppForm } from "../api/client";
import { useAppForm, useDeployForm, useSaveAppForm, useSession } from "../api/hooks";
import { HealthSleepCard } from "@/components/app-form/HealthSleepCard";
import { DependenciesCard } from "@/components/edit-app/DependenciesCard";
import { RuntimeCard } from "@/components/edit-app/RuntimeCard";
import { SectionNavigator } from "@/components/edit-app/SectionNavigator";
import { StorageCard } from "@/components/edit-app/StorageCard";
import { UnsavedBar } from "@/components/edit-app/UnsavedBar";
import { YamlPreviewCard } from "@/components/edit-app/YamlPreviewCard";
import { FieldError } from "@/components/field";
import { Notice } from "@/components/notice";
import { PageActions, PageHead, PageSub } from "@/components/page";
import { FormCardSkeleton } from "@/components/skeletons";
import { Button } from "@/components/ui/button";
import { buildYamlDiffPreview } from "@/lib/app-yaml";
import { isPinnedImage, parseMemMib, validateAppFields } from "@/lib/app-rules";
import { useUnsavedGuard } from "@/lib/use-unsaved-guard";

export function EditAppPage({ name }: { name: string }) {
  const session = useSession();
  const form = useAppForm(name);
  const presets = useDeployForm();
  const save = useSaveAppForm(name);
  const [draft, setDraft] = useState<AppForm | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [resolving, setResolving] = useState(false);
  const [copiedYaml, setCopiedYaml] = useState(false);
  const [localErrors, setLocalErrors] = useState<Record<string, string>>({});

  useEffect(() => {
    if (form.data && draft === null) setDraft(form.data.form);
  }, [form.data, draft]);

  const error = save.error instanceof ApiError ? save.error : null;
  const canOperate = session.data?.can_operate ?? false;
  const original = form.data?.form ?? null;
  const current = draft ?? original;
  const dirty = Boolean(draft && original && JSON.stringify(draft) !== JSON.stringify(original));
  useUnsavedGuard(dirty);

  const isMac = useMemo(() => typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform), []);

  const patch = (change: Partial<AppForm>) => {
    setLocalErrors({});
    setDraft((old) => (old ? { ...old, ...change } : old));
  };

  const handleDiscard = () => {
    if (!original) return;
    setDraft(original);
    setLocalErrors({});
    setNotice(null);
  };

  const profiles = presets.data?.profiles ?? [];
  const floor = profiles.find((profile) => profile.name === current?.profile)?.floor_mib;
  const existingApps = form.data?.existing_apps ?? [];
  const existingDeployments = form.data?.existing_deployments ?? [];

  const linkCandidates = useMemo(() => {
    const dep = current?.deployment.trim() || null;
    return existingApps
      .filter((app) => (dep ? app.deployment === dep : app.deployment === null))
      .map((app) => app.name);
  }, [existingApps, current?.deployment]);

  const sectionDirty = useMemo(() => {
    if (!current || !original) {
      return { runtime: false, health: false, storage: false, deps: false, count: 0 };
    }
    const runtime =
      current.image !== original.image ||
      current.deployment !== original.deployment ||
      current.profile !== original.profile ||
      current.mem !== original.mem ||
      current.cpu !== original.cpu;
    const health =
      current.health !== original.health ||
      current.health_path !== original.health_path ||
      current.idle_timeout !== original.idle_timeout ||
      current.cold_start_budget !== original.cold_start_budget;
    const storage =
      current.backup_hour !== original.backup_hour ||
      current.backup_keep !== original.backup_keep ||
      JSON.stringify(current.volumes) !== JSON.stringify(original.volumes);
    const deps =
      current.env_file !== original.env_file || JSON.stringify(current.links) !== JSON.stringify(original.links);

    const count = [runtime, health, storage, deps].filter(Boolean).length;
    return { runtime, health, storage, deps, count };
  }, [current, original]);

  const yamlDiffPreview = useMemo(
    () => (current ? buildYamlDiffPreview(name, current, original, dirty) : []),
    [current, original, name, dirty],
  );

  const fieldErrors = { ...localErrors, ...(error?.fields ?? {}) };

  const submitForm = useCallback(async () => {
    if (!current || resolving || save.isPending) return;
    setNotice(null);
    const clientErrors = validateAppFields(current, profiles);
    if (Object.keys(clientErrors).length > 0) {
      setLocalErrors(clientErrors);
      return;
    }

    let nextForm = current;
    if (!isPinnedImage(current.image)) {
      setResolving(true);
      try {
        const res = await api.resolveImage(current.image.trim());
        nextForm = { ...current, image: res.pinned };
        setDraft(nextForm);
      } catch (err) {
        const msg = err instanceof ApiError ? err.message : "Could not resolve image digest.";
        setLocalErrors({
          image: `${msg} Paste a repo:tag@sha256:... reference or add registry credentials.`,
        });
        setResolving(false);
        return;
      }
      setResolving(false);
    }

    save.mutate(nextForm, {
      onSuccess: () => {
        setDraft(nextForm);
        setNotice(`Saved ${name}. Reconciling changes now.`);
      },
    });
  }, [current, resolving, save, profiles, name]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.defaultPrevented) return;
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "s") {
        event.preventDefault();
        if (canOperate) void submitForm();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [canOperate, submitForm]);

  const onProfileChange = (nextProfile: string) => {
    if (!current) return;
    const nextFloor = profiles.find((p) => p.name === nextProfile)?.floor_mib;
    const currentMem = parseMemMib(current.mem);
    if (nextFloor && (currentMem === null || currentMem < nextFloor)) {
      patch({ profile: nextProfile, mem: `${nextFloor}MiB` });
    } else {
      patch({ profile: nextProfile });
    }
  };

  const handleCopyYaml = async () => {
    if (yamlDiffPreview.length === 0) return;
    try {
      await navigator.clipboard.writeText(yamlDiffPreview.map((item) => item.line).join("\n"));
      setCopiedYaml(true);
      setTimeout(() => setCopiedYaml(false), 1600);
    } catch {
      // Ignore clipboard failures in restricted contexts
    }
  };

  const parsedCurrentMem = current ? parseMemMib(current.mem) : null;

  return (
    <div className="pb-16">
      <PageHead>
        <div>
          <div className="mb-1 flex items-center gap-1.5 text-[12px] text-muted">
            <Link to="/apps" className="text-muted transition-colors hover:text-fg">
              Apps
            </Link>
            <span className="text-faint">/</span>
            <Link to="/apps/$name" params={{ name }} className="font-mono text-muted transition-colors hover:text-fg">
              {name}
            </Link>
            <span className="text-faint">/</span>
            <span className="text-fg-2">Configure</span>
          </div>
          <h1>Configure {name}</h1>
          <PageSub>Updates apps.yaml and applies changes automatically. Image tags resolve to sha256 on save.</PageSub>
        </div>

        <PageActions>
          <Button variant="ghost" size="sm" className="border border-border" asChild>
            <Link to="/apps/$name" params={{ name }}>
              <ArrowLeft aria-hidden="true" />
              Back
            </Link>
          </Button>
          <Button variant="default" size="sm" asChild>
            <Link to="/apps/$name/env" params={{ name }}>
              <KeyRound aria-hidden="true" />
              Secrets
            </Link>
          </Button>
          {canOperate && dirty ? (
            <Button
              type="button"
              variant="ghost"
              size="sm"
              disabled={resolving || save.isPending}
              onClick={handleDiscard}
            >
              <RotateCcw aria-hidden="true" />
              Discard
            </Button>
          ) : null}
          {canOperate ? (
            <Button
              type="button"
              variant="primary"
              size="sm"
              disabled={!dirty || resolving || save.isPending}
              onClick={() => void submitForm()}
            >
              {resolving || save.isPending ? (
                <LoaderCircle aria-hidden="true" className="motion-safe:animate-spin" />
              ) : (
                <Check aria-hidden="true" />
              )}
              {resolving ? "Resolving digest…" : save.isPending ? "Saving…" : "Save changes"}
            </Button>
          ) : null}
        </PageActions>
      </PageHead>

      <div id="toasts" aria-live="polite">
        {notice ? (
          <Notice tone="notice" onDismiss={() => setNotice(null)} className="mb-4">
            {notice}
          </Notice>
        ) : null}
        {error ? (
          <Notice tone="error" onDismiss={() => save.reset()} className="mb-4">
            {error.message}
          </Notice>
        ) : null}
      </div>

      {form.isPending || !current ? (
        <FormCardSkeleton fields={9} />
      ) : form.isError ? (
        <FieldError>{(form.error as ApiError).message}</FieldError>
      ) : (
        <div className="grid grid-cols-1 items-start gap-5 xl:grid-cols-[minmax(0,1fr)_19rem]">
          <form
            id="edit-app-form"
            className="flex flex-col gap-4"
            onSubmit={(event) => {
              event.preventDefault();
              void submitForm();
            }}
          >
            <RuntimeCard
              current={current}
              fieldErrors={fieldErrors}
              profiles={profiles}
              floor={floor}
              dirty={sectionDirty.runtime}
              patch={patch}
              onProfileChange={onProfileChange}
              existingDeployments={existingDeployments}
              parsedCurrentMem={parsedCurrentMem}
            />

            <div id="section-health" className="scroll-mt-6">
              <HealthSleepCard
                current={current}
                fieldErrors={fieldErrors}
                dirty={sectionDirty.health}
                onPatch={patch}
              />
            </div>

            <StorageCard
              current={current}
              fieldErrors={fieldErrors}
              dirty={sectionDirty.storage}
              patch={patch}
            />

            <DependenciesCard
              name={name}
              current={current}
              fieldErrors={fieldErrors}
              dirty={sectionDirty.deps}
              linkCandidates={linkCandidates}
              patch={patch}
            />
          </form>

          <aside className="flex flex-col gap-4 xl:sticky xl:top-6">
            <SectionNavigator current={current} sectionDirty={sectionDirty} />
            <YamlPreviewCard
              preview={yamlDiffPreview}
              dirty={dirty}
              copied={copiedYaml}
              onCopy={() => void handleCopyYaml()}
            />
          </aside>
        </div>
      )}

      {canOperate && dirty ? (
        <UnsavedBar
          count={sectionDirty.count}
          isMac={isMac}
          resolving={resolving}
          pending={save.isPending}
          onDiscard={handleDiscard}
          onSave={() => void submitForm()}
        />
      ) : null}
    </div>
  );
}
