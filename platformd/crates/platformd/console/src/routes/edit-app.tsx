import { Link } from "@tanstack/react-router";
import { ArrowLeft, Check, KeyRound, LoaderCircle, RotateCcw } from "lucide-react";

import { ApiError } from "../api/client";
import { HealthSleepCard } from "@/components/app-form/HealthSleepCard";
import { DependenciesCard } from "@/components/edit-app/DependenciesCard";
import { RuntimeCard } from "@/components/edit-app/RuntimeCard";
import { SectionNavigator } from "@/components/edit-app/SectionNavigator";
import { StorageCard } from "@/components/edit-app/StorageCard";
import { UnsavedBar } from "@/components/edit-app/UnsavedBar";
import { useEditApp } from "@/components/edit-app/use-edit-app";
import { YamlPreviewCard } from "@/components/edit-app/YamlPreviewCard";
import { FieldError } from "@/components/field";
import { PageActions, PageHead, PageSub } from "@/components/page";
import { ManagedByProjectBanner } from "@/components/projects/project-badge";
import { RoutePanel } from "@/components/projects/route-panel";
import { FormCardSkeleton } from "@/components/skeletons";
import { Button } from "@/components/ui/button";

export function EditAppPage({ name }: { name: string }) {
  const state = useEditApp(name);
  const { form, presets, save, canOperate, current, dirty, fieldErrors, saving, resolving } = state;

  return (
    <div className="min-w-0 w-full pb-24 sm:pb-20">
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
              onClick={state.handleDiscard}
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
              onClick={() => void state.submitForm()}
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
                void state.submitForm();
              }}
            >
              <fieldset disabled={Boolean(form.data?.project)} className="contents">
                <div className="scroll-mt-6">
                  <RuntimeCard
                    current={current}
                    fieldErrors={fieldErrors}
                    profiles={state.profiles}
                    floor={state.floor}
                    dirty={state.sectionDirty.runtime}
                    patch={state.patch}
                    onProfileChange={state.onProfileChange}
                    existingDeployments={state.existingDeployments}
                    parsedCurrentMem={state.parsedCurrentMem}
                  />
                </div>

                <div id="section-health" className="min-w-0 scroll-mt-6">
                  <HealthSleepCard
                    current={current}
                    fieldErrors={fieldErrors}
                    dirty={state.sectionDirty.health}
                    onPatch={state.patch}
                  />
                </div>

                <div className="min-w-0 scroll-mt-6">
                  <StorageCard
                    current={current}
                    fieldErrors={fieldErrors}
                    dirty={state.sectionDirty.storage}
                    patch={state.patch}
                  />
                </div>

                <div className="scroll-mt-6">
                  <DependenciesCard
                    name={name}
                    current={current}
                    fieldErrors={fieldErrors}
                    dirty={state.sectionDirty.deps}
                    linkCandidates={state.linkCandidates}
                    patch={state.patch}
                  />
                </div>
              </fieldset>
            </form>
          </div>

          <aside className="flex min-w-0 flex-col gap-4 xl:sticky xl:top-6">
            <SectionNavigator current={current} sectionDirty={state.sectionDirty} />
            <YamlPreviewCard
              preview={state.yamlDiffPreview}
              dirty={dirty}
              copied={state.copiedYaml}
              onCopy={() => void state.handleCopyYaml()}
            />
          </aside>
        </div>
      )}

      {canOperate && dirty && !form.data?.project ? (
        <UnsavedBar
          count={state.sectionDirty.count}
          isMac={state.isMac}
          resolving={resolving}
          pending={save.isPending}
          onDiscard={state.handleDiscard}
          onSave={() => void state.submitForm()}
        />
      ) : null}
    </div>
  );
}
