import { useState } from "react";
import { Link } from "@tanstack/react-router";
import { ArrowCounterClockwise, ArrowLeft, Check, CircleNotch, Key } from "@phosphor-icons/react";

import { ApiError } from "../api/client";
import { HealthSleepCard } from "@/components/app-form/HealthSleepCard";
import { DependenciesCard } from "@/components/edit-app/DependenciesCard";
import { RuntimeCard } from "@/components/edit-app/RuntimeCard";
import { StorageCard } from "@/components/edit-app/StorageCard";
import { UnsavedBar } from "@/components/edit-app/UnsavedBar";
import { useEditApp } from "@/components/edit-app/use-edit-app";
import { PageActions, PageBreadcrumb, PageHead, PageSub, RetryEmpty } from "@/components/page";
import { ManagedByProjectBanner } from "@/components/projects/project-badge";
import { RoutePanel } from "@/components/projects/route-panel";
import { EditAppSkeleton } from "@/components/skeletons";
import { Button } from "@/components/ui/button";
import { handleTabListKeyDown } from "@/lib/a11y";

type EditAppTab = "general" | "health" | "storage";

export function EditAppPage({ name }: { name: string }) {
  const state = useEditApp(name);
  const { form, presets, save, canOperate, current, dirty, fieldErrors, saving, resolving } = state;
  const [tab, setTab] = useState<EditAppTab>("general");

  const tabs: { id: EditAppTab; label: string; dirty: boolean }[] = [
    { id: "general", label: "General", dirty: state.sectionDirty.runtime },
    { id: "health", label: "Health & Sleep", dirty: state.sectionDirty.health },
    {
      id: "storage",
      label: "Storage & Links",
      dirty: state.sectionDirty.storage || state.sectionDirty.deps,
    },
  ];

  return (
    <div className="flex min-w-0 w-full flex-1 flex-col pb-24 sm:pb-20">
      <PageHead className="mb-6">
        <div className="flex min-w-0 flex-col">
          <PageBreadcrumb
            items={[
              { label: "Apps", to: "/apps" },
              { label: name, to: "/apps/$name", params: { name }, mono: true },
              { label: "Configure" },
            ]}
          />

          <div className="min-w-0">
            <h1 className="break-words">Configure {name}</h1>
            <PageSub>
              Manage public domain routing, runtime resources, health checks, storage, and dependencies. Changes are
              applied automatically when saved.
            </PageSub>
          </div>
        </div>

        <PageActions>
          <Button variant="default" size="sm" className="w-full sm:w-auto" asChild>
            <Link to="/apps/$name" params={{ name }}>
              <ArrowLeft aria-hidden="true" />
              Back
            </Link>
          </Button>

          <Button variant="default" size="sm" className="w-full sm:w-auto" asChild>
            <Link to="/apps/$name/env" params={{ name }}>
              <Key aria-hidden="true" />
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
              <ArrowCounterClockwise aria-hidden="true" />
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
                <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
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
        <div className="mb-4 rounded-card border border-red-border bg-red-soft px-4 py-3 text-[13px] text-red">
          {fieldErrors.form ?? fieldErrors.spec}
        </div>
      ) : null}

      {form.isPending ? (
        <EditAppSkeleton />
      ) : form.isError ? (
        <RetryEmpty
          message={form.error instanceof ApiError ? form.error.message : "Could not load this app's configuration."}
          onRetry={() => void form.refetch()}
        />
      ) : !current ? (
        <EditAppSkeleton />
      ) : (
        <div className="flex min-w-0 flex-col gap-4">
          <div
            role="tablist"
            aria-label="Configuration sections"
            onKeyDown={(event) => handleTabListKeyDown(event, tabs.map((t) => t.id), tab, setTab)}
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
                  tabIndex={active ? 0 : -1}
                  onClick={() => setTab(item.id)}
                  className={`relative -mb-px inline-flex cursor-pointer items-center gap-1.5 border-b-2 bg-transparent pb-2.5 text-[13px] font-medium transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-fg [@media(max-width:820px)]:min-h-11 ${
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

          {tab === "general" && current.kind === "web" ? (
            <div id="section-route" className="min-w-0 scroll-mt-6">
              <RoutePanel names={[name]} dnsSuffix={presets.data?.dns_suffix} />
            </div>
          ) : null}

          <form
            id="edit-app-form"
            noValidate
            className="flex min-w-0 flex-col gap-4"
            onSubmit={(event) => {
              event.preventDefault();
              void state.submitForm();
            }}
          >
            <fieldset disabled={Boolean(form.data?.project)} className="contents">
              {tab === "general" ? (
                <div className="scroll-mt-6">
                  <RuntimeCard
                    current={current}
                    fieldErrors={fieldErrors}
                    dirty={state.sectionDirty.runtime}
                    patch={state.patch}
                    existingDeployments={state.existingDeployments}
                    parsedCurrentMem={state.parsedCurrentMem}
                    enforceLimits={form.data?.enforce_limits}
                  />
                </div>
              ) : null}

              {tab === "health" ? (
                <div id="section-health" className="min-w-0 scroll-mt-6">
                  <HealthSleepCard
                    current={current}
                    fieldErrors={fieldErrors}
                    dirty={state.sectionDirty.health}
                    scaleToZero={form.data?.scale_to_zero}
                    onPatch={state.patch}
                  />
                </div>
              ) : null}

              {tab === "storage" ? (
                <>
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
                </>
              ) : null}
            </fieldset>
          </form>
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
