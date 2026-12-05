import { Link } from "@tanstack/react-router";
import { useCallback, useEffect, useMemo, useState } from "react";
import { ArrowLeft, Check, KeyRound, LoaderCircle } from "lucide-react";

import { api, ApiError } from "../api/client";
import type { AppForm } from "../api/client";
import { useAppForm, useDeployForm, useSaveAppForm, useSession } from "../api/hooks";
import { HealthSleepCard } from "@/components/app-form/HealthSleepCard";
import { ImageField } from "@/components/app-form/ImageField";
import { LinkPicker } from "@/components/app-form/LinkPicker";
import { StorageBackupFields } from "@/components/app-form/StorageBackupFields";
import { FieldError, Hint } from "@/components/field";
import { Notice } from "@/components/notice";
import { FormCardSkeleton } from "@/components/skeletons";
import { PageActions, PageHead, PageSub } from "@/components/page";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardFooter, CardHeader, CardTitle } from "@/components/ui/card";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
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
  const [localErrors, setLocalErrors] = useState<Record<string, string>>({});

  useEffect(() => {
    if (form.data && draft === null) setDraft(form.data.form);
  }, [form.data, draft]);

  const error = save.error instanceof ApiError ? save.error : null;
  const canOperate = session.data?.can_operate ?? false;
  const current = draft ?? form.data?.form ?? null;
  const dirty = Boolean(draft && form.data && JSON.stringify(draft) !== JSON.stringify(form.data.form));
  useUnsavedGuard(dirty);

  const patch = (change: Partial<AppForm>) => {
    setLocalErrors({});
    setDraft((old) => (old ? { ...old, ...change } : old));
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

  return (
    <>
      <PageHead>
        <div>
          <div className="mb-1 flex items-center gap-1.5 text-[12px] text-muted">
            <Link to="/apps" className="text-muted hover:text-fg">
              Apps
            </Link>
            <span>/</span>
            <Link to="/apps/$name" params={{ name }} className="font-mono text-muted hover:text-fg">
              {name}
            </Link>
            <span>/</span>
            <span className="text-fg-2">Configure</span>
          </div>
          <h1>Configure {name}</h1>
          <PageSub>Updates apps.yaml and applies changes automatically. Image tags resolve to sha256 on save.</PageSub>
        </div>
        <PageActions>
          <Button variant="default" size="sm" asChild>
            <Link to="/apps/$name/env" params={{ name }}>
              <KeyRound aria-hidden="true" />
              Secrets
            </Link>
          </Button>
          <Button variant="ghost" size="sm" className="border border-border" asChild>
            <Link to="/apps/$name" params={{ name }}>
              <ArrowLeft aria-hidden="true" />
              Back
            </Link>
          </Button>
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
        <form
          className="flex flex-col gap-4"
          onSubmit={(event) => {
            event.preventDefault();
            void submitForm();
          }}
        >
          <Card>
            <CardHeader>
              <CardTitle>Image &amp; Runtime</CardTitle>
            </CardHeader>
            <CardContent className="grid grid-cols-3 gap-4 pt-4 [@media(max-width:820px)]:grid-cols-1">
              <ImageField
                id="edit-image"
                value={current.image}
                error={fieldErrors.image}
                onChange={(image) => patch({ image })}
              />

              <div className="flex flex-col gap-1.5">
                <Label htmlFor="edit-deployment">Deployment</Label>
                <Input
                  id="edit-deployment"
                  list="edit-deployment-names"
                  value={current.deployment}
                  placeholder="Ungrouped"
                  spellCheck={false}
                  autoComplete="off"
                  aria-invalid={fieldErrors.deployment ? true : undefined}
                  onChange={(event) => patch({ deployment: event.target.value.trim().toLowerCase() })}
                  className="h-8 bg-bg font-mono text-[12.5px]"
                />
                {existingDeployments.length > 0 ? (
                  <datalist id="edit-deployment-names">
                    {existingDeployments.map((dep) => (
                      <option key={dep} value={dep} />
                    ))}
                  </datalist>
                ) : null}
                {fieldErrors.deployment ? <FieldError>{fieldErrors.deployment}</FieldError> : null}
              </div>

              <div className="flex flex-col gap-1.5">
                <Label htmlFor="edit-port">Port (fixed at creation)</Label>
                <Input id="edit-port" value={current.port} readOnly disabled className="h-8 font-mono text-[12.5px]" />
                <Hint>Delete and recreate the app to change its port.</Hint>
              </div>

              <div className="flex flex-col gap-1.5">
                <Label htmlFor="edit-profile">Profile</Label>
                <Select value={current.profile} onValueChange={onProfileChange}>
                  <SelectTrigger id="edit-profile" className="h-8 w-full bg-bg text-[12.5px]">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {profiles.map((profile) => (
                      <SelectItem key={profile.name} value={profile.name}>
                        {profile.label} ({profile.floor_mib} MiB min)
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </div>

              <div className="flex flex-col gap-1.5">
                <Label htmlFor="edit-mem">Memory</Label>
                <Input
                  id="edit-mem"
                  value={current.mem}
                  spellCheck={false}
                  aria-invalid={fieldErrors.mem ? true : undefined}
                  onChange={(event) => patch({ mem: event.target.value })}
                  className="h-8 bg-bg font-mono text-[12.5px] aria-[invalid=true]:border-red"
                />
                {fieldErrors.mem ? (
                  <FieldError>{fieldErrors.mem}</FieldError>
                ) : floor ? (
                  <Hint>Floor for {current.profile}: {floor}MiB</Hint>
                ) : null}
              </div>

              <div className="flex flex-col gap-1.5">
                <Label htmlFor="edit-cpu">CPU cores</Label>
                <Input
                  id="edit-cpu"
                  value={current.cpu}
                  spellCheck={false}
                  aria-invalid={fieldErrors.cpu ? true : undefined}
                  onChange={(event) => patch({ cpu: event.target.value })}
                  className="h-8 bg-bg font-mono text-[12.5px] aria-[invalid=true]:border-red"
                />
                {fieldErrors.cpu ? <FieldError>{fieldErrors.cpu}</FieldError> : <Hint>0.1 to 4.0</Hint>}
              </div>
            </CardContent>
          </Card>

          <HealthSleepCard current={current} fieldErrors={fieldErrors} onPatch={patch} />

          <Card>
            <CardHeader>
              <CardTitle>Storage &amp; Backups</CardTitle>
            </CardHeader>
            <CardContent className="pt-4">
              <StorageBackupFields
                idPrefix="edit"
                volumes={current.volumes}
                backupHour={current.backup_hour}
                backupKeep={current.backup_keep}
                volumeError={fieldErrors.volumes}
                hourError={fieldErrors.backup_hour}
                keepError={fieldErrors.backup_keep}
                onVolumesChange={(volumes) => patch({ volumes })}
                onBackupChange={(change) => patch(change)}
              />
            </CardContent>
          </Card>

          <Card>
            <CardHeader>
              <CardTitle>Dependencies &amp; Environment</CardTitle>
            </CardHeader>
            <CardContent className="flex flex-col gap-4 pt-4">
              <LinkPicker
                id="edit-links"
                value={current.links}
                candidates={linkCandidates}
                error={fieldErrors.links}
                onChange={(links) => patch({ links })}
              />

              <label
                htmlFor="edit-env-file"
                className="flex cursor-pointer items-center gap-2.5 text-[12.5px] text-fg-2 select-none"
              >
                <Checkbox
                  id="edit-env-file"
                  checked={current.env_file}
                  onCheckedChange={(checked) => patch({ env_file: checked === true })}
                />
                <span>
                  Load <code className="font-mono text-fg">{name}.env</code> secrets file on startup
                </span>
              </label>
            </CardContent>

            <CardFooter className="justify-between">
              <span className="text-[12px] text-muted">
                {dirty ? "Unsaved changes" : "In sync with apps.yaml"}
              </span>
              {canOperate ? (
                <Button type="submit" variant="primary" disabled={resolving || save.isPending}>
                  {resolving || save.isPending ? (
                    <LoaderCircle aria-hidden="true" className="motion-safe:animate-spin" />
                  ) : (
                    <Check aria-hidden="true" />
                  )}
                  {resolving ? "Resolving digest…" : save.isPending ? "Saving…" : "Save changes"}
                </Button>
              ) : (
                <Hint>Saving needs the operator role.</Hint>
              )}
            </CardFooter>
          </Card>
        </form>
      )}
    </>
  );
}
