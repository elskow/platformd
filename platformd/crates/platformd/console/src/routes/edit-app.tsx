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
import { PageActions, PageHead, PageSub } from "@/components/page";
import { ManagedByProjectBanner } from "@/components/projects/project-badge";
import { RoutePanel } from "@/components/projects/route-panel";
import { FormCardSkeleton } from "@/components/skeletons";
import { Button } from "@/components/ui/button";
import { useToast } from "@/components/ui/toast";

import { errorMessage } from "@/lib/errors";
import { buildYamlDiffPreview } from "@/lib/app-yaml";
import { isPinnedImage, parseMemMib, validateAppFields } from "@/lib/app-rules";
import { sectionDirty as computeSectionDirty } from "@/lib/app-sections";
import { useUnsavedGuard } from "@/lib/use-unsaved-guard";

export function EditAppPage({ name }: { name: string }) {
  const session = useSession();
  const form = useAppForm(name);
  const presets = useDeployForm();
  const save = useSaveAppForm(name);
  const toast = useToast();

  const [draft, setDraft] = useState<AppForm | null>(null);
  const [resolving, setResolving] = useState(false);
  const [copiedYaml, setCopiedYaml] = useState(false);
  const [localErrors, setLocalErrors] = useState<Record<string, string>>({});

  useEffect(() => {
    if (form.data && draft === null) {
      setDraft(form.data.form);
    }
  }, [form.data, draft]);

  const canOperate = session.data?.can_operate ?? false;
  const original = form.data?.form ?? null;
  const current = draft ?? original;

  const error = save.error instanceof ApiError ? save.error : null;

  const dirty = Boolean(draft && original && JSON.stringify(draft) !== JSON.stringify(original));

  useUnsavedGuard(dirty);

  const isMac = useMemo(() => typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform), []);

  const patch = useCallback((change: Partial<AppForm>) => {
    setLocalErrors({});
    setDraft((old) => (old ? { ...old, ...change } : old));
  }, []);

  const handleDiscard = useCallback(() => {
    if (!original) return;

    setDraft(original);
    setLocalErrors({});
    save.reset();
  }, [original, save]);

  const profiles = presets.data?.profiles ?? [];

  const floor = profiles.find((profile) => profile.name === current?.profile)?.floor_mib;

  const existingApps = form.data?.existing_apps ?? [];
  const existingDeployments = form.data?.existing_deployments ?? [];

  const linkCandidates = useMemo(() => {
    const deployment = current?.deployment.trim() || null;

    return existingApps
      .filter((app) => (deployment ? app.deployment === deployment : app.deployment === null))
      .map((app) => app.name);
  }, [existingApps, current?.deployment]);

  const sectionDirty = useMemo(() => computeSectionDirty(current, original), [current, original]);

  const yamlDiffPreview = useMemo(
    () => (current ? buildYamlDiffPreview(name, current, original, dirty) : []),
    [current, original, name, dirty],
  );

  const fieldErrors = {
    ...localErrors,
    ...(error?.fields ?? {}),
  };

  const submitForm = useCallback(async () => {
    if (!current || resolving || save.isPending || !canOperate || form.data?.project) {
      return;
    }

    const clientErrors = validateAppFields(current, profiles);

    if (Object.keys(clientErrors).length > 0) {
      setLocalErrors(clientErrors);
      return;
    }

    let nextForm = current;

    if (!isPinnedImage(current.image)) {
      setResolving(true);

      try {
        const result = await api.resolveImage(current.image.trim());

        nextForm = {
          ...current,
          image: result.pinned,
        };

        setDraft(nextForm);
      } catch (err) {
        const message = err instanceof ApiError ? err.message : "Could not resolve image digest.";

        setLocalErrors({
          image: `${message} Paste a repo:tag@sha256:... reference or add registry credentials.`,
        });

        setResolving(false);
        return;
      }

      setResolving(false);
    }

    save.mutate(nextForm, {
      onSuccess: () => {
        setDraft(nextForm);
        setLocalErrors({});
        toast.success(`Saved ${name}. Reconciling changes now.`);
      },
      onError: (error) => {
        const detail =
          error instanceof ApiError && error.fields
            ? error.fields.form ?? error.fields.spec ?? error.message
            : errorMessage(error, `Could not save ${name}.`);
        toast.error(detail);
      },
    });
  }, [current, resolving, save, canOperate, profiles, name, form.data?.project]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.defaultPrevented) return;

      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "s") {
        event.preventDefault();

        if (canOperate) {
          void submitForm();
        }
      }
    };

    window.addEventListener("keydown", onKeyDown);

    return () => {
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [canOperate, submitForm]);

  const onProfileChange = (nextProfile: string) => {
    if (!current) return;

    const nextFloor = profiles.find((profile) => profile.name === nextProfile)?.floor_mib;

    const currentMem = parseMemMib(current.mem);

    if (nextFloor && (currentMem === null || currentMem < nextFloor)) {
      patch({
        profile: nextProfile,
        mem: `${nextFloor}MiB`,
      });
    } else {
      patch({ profile: nextProfile });
    }
  };

  const handleCopyYaml = async () => {
    if (yamlDiffPreview.length === 0) return;

    try {
      await navigator.clipboard.writeText(yamlDiffPreview.map((item) => item.line).join("\n"));

      setCopiedYaml(true);
      window.setTimeout(() => setCopiedYaml(false), 1600);
    } catch {
      // Clipboard access can be unavailable in restricted contexts.
    }
  };

  const parsedCurrentMem = current ? parseMemMib(current.mem) : null;

  const saving = resolving || save.isPending;

  return (
    <div className="min-w-0 w-full pb-24 sm:pb-20">
      {/* Page heading */}
      <PageHead>
        <div className="flex min-w-0 flex-col gap-3">
          <nav
            aria-label="Breadcrumb"
            className="flex min-w-0 flex-wrap items-center gap-x-1.5 gap-y-1 text-[12px] text-muted"
          >
            <Link to="/apps" className="shrink-0 text-muted transition-colors hover:text-fg">
              Apps
            </Link>

            <span className="text-faint">/</span>

            <Link
              to="/apps/$name"
              params={{ name }}
              className="min-w-0 max-w-full truncate font-mono text-muted transition-colors hover:text-fg"
            >
              {name}
            </Link>

            <span className="text-faint">/</span>

            <span className="shrink-0 text-fg-2">Configure</span>
          </nav>

          <div className="min-w-0">
            <h1 className="break-words">Configure {name}</h1>

            <PageSub>
              Manage public domain routing, runtime resources, health checks, storage, and dependencies. Changes are
              applied automatically when saved.
            </PageSub>
          </div>
        </div>

        <PageActions>
          <Button variant="ghost" size="sm" className="w-full border border-border sm:w-auto" asChild>
            <Link to="/apps/$name" params={{ name }}>
              <ArrowLeft aria-hidden="true" />
              Back
            </Link>
          </Button>

          <Button variant="default" size="sm" className="w-full sm:w-auto" asChild>
            <Link to="/apps/$name/env" params={{ name }}>
              <KeyRound aria-hidden="true" />
              Secrets
            </Link>
          </Button>

          {canOperate && dirty && !form.data?.project ? (
            <Button
              type="button"
              variant="ghost"
              size="sm"
              className="w-full sm:w-auto"
              disabled={saving}
              onClick={handleDiscard}
            >
              <RotateCcw aria-hidden="true" />
              Discard
            </Button>
          ) : null}

          {canOperate && !form.data?.project ? (
            <Button
              type="button"
              variant="primary"
              size="sm"
              className="w-full sm:w-auto"
              disabled={!dirty || saving}
              onClick={() => void submitForm()}
            >
              {saving ? (
                <LoaderCircle aria-hidden="true" className="motion-safe:animate-spin" />
              ) : (
                <Check aria-hidden="true" />
              )}

              {resolving ? "Resolving digest…" : save.isPending ? "Saving…" : "Save changes"}
            </Button>
          ) : null}
        </PageActions>
      </PageHead>

      {form.data?.project ? <ManagedByProjectBanner project={form.data.project} /> : null}

      {fieldErrors.form || fieldErrors.spec ? (
        <div className="mb-4 rounded-lg border border-red/40 bg-red-soft/60 px-4 py-3 text-[13px] text-red">
          {fieldErrors.form ?? fieldErrors.spec}
        </div>
      ) : null}

      {/* Loading state */}
      {form.isPending ? (
        <FormCardSkeleton fields={9} />
      ) : form.isError ? (
        <FieldError>
          {form.error instanceof ApiError ? form.error.message : "Could not load this app's configuration."}
        </FieldError>
      ) : !current ? (
        <FormCardSkeleton fields={9} />
      ) : (
        <div className="grid min-w-0 grid-cols-1 items-start gap-4 lg:gap-5 xl:grid-cols-[minmax(0,1fr)_minmax(17rem,20rem)]">
          {/* Main configuration column */}
          <div className="flex min-w-0 flex-col gap-4">
            {current.kind === "web" ? (
              <div id="section-route" className="min-w-0 scroll-mt-6">
                <RoutePanel names={[name]} dnsSuffix={presets.data?.dns_suffix} />
              </div>
            ) : null}

            <form
              id="edit-app-form"
              className="flex min-w-0 flex-col gap-4"
              onSubmit={(event) => {
                event.preventDefault();
                void submitForm();
              }}
            >
              <fieldset disabled={Boolean(form.data?.project)} className="contents">
                <div id="section-runtime" className="scroll-mt-6">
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
                </div>

                <div id="section-health" className="min-w-0 scroll-mt-6">
                  <HealthSleepCard
                    current={current}
                    fieldErrors={fieldErrors}
                    dirty={sectionDirty.health}
                    onPatch={patch}
                  />
                </div>

                <div className="min-w-0 scroll-mt-6">
                  <StorageCard current={current} fieldErrors={fieldErrors} dirty={sectionDirty.storage} patch={patch} />
                </div>

                <div id="section-deps" className="min-w-0 scroll-mt-6">
                  <DependenciesCard
                    name={name}
                    current={current}
                    fieldErrors={fieldErrors}
                    dirty={sectionDirty.deps}
                    linkCandidates={linkCandidates}
                    patch={patch}
                  />
                </div>
              </fieldset>
            </form>
          </div>

          {/* Configuration navigation and YAML preview */}
          <aside className="flex min-w-0 flex-col gap-4 xl:sticky xl:top-6">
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

      {/* Persistent unsaved-changes bar */}
      {canOperate && dirty && !form.data?.project ? (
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
