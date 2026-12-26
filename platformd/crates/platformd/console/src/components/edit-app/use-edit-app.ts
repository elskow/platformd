import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { api, ApiError } from "../../api/client";
import type { AppForm } from "../../api/client";
import { useAppForm, useDeployForm, useSaveAppForm, useSession } from "../../api/hooks";
import { useToast } from "@/components/ui/toast";
import { errorMessage } from "@/lib/errors";
import { buildYamlDiffPreview } from "@/lib/app-yaml";
import { isPinnedImage, parseMemMib, validateAppFields } from "@/lib/app-rules";
import { sectionDirty as computeSectionDirty } from "@/lib/app-sections";
import { useUnsavedGuard } from "@/lib/use-unsaved-guard";

export function useEditApp(name: string) {
  const session = useSession();
  const canOperate = session.data?.can_operate ?? false;
  const form = useAppForm(name);
  const presets = useDeployForm(canOperate);
  const save = useSaveAppForm(name);
  const toast = useToast();

  const [draft, setDraft] = useState<AppForm | null>(null);
  const [resolving, setResolving] = useState(false);
  const [copiedYaml, setCopiedYaml] = useState(false);
  const [localErrors, setLocalErrors] = useState<Record<string, string>>({});
  const copyTimerRef = useRef<number | null>(null);

  useEffect(() => {
    return () => {
      if (copyTimerRef.current !== null) window.clearTimeout(copyTimerRef.current);
    };
  }, []);

  const original = form.data?.form ?? null;
  const current = draft ?? original;
  const error = save.error instanceof ApiError ? save.error : null;
  const dirty = Boolean(draft && original && JSON.stringify(draft) !== JSON.stringify(original));

  useUnsavedGuard(dirty);

  const isMac = useMemo(
    () => typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform),
    [],
  );

  const patch = useCallback(
    (change: Partial<AppForm>) => {
      setLocalErrors({});
      setDraft((old) => {
        const base = old ?? original;
        return base ? { ...base, ...change } : old;
      });
    },
    [original],
  );

  const handleDiscard = useCallback(() => {
    setDraft(null);
    setLocalErrors({});
    save.reset();
  }, [save]);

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
        nextForm = { ...current, image: result.pinned };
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
        setDraft(null);
        setLocalErrors({});
        toast.success(`Saved ${name}. Reconciling changes now.`);
      },
      onError: (err) => {
        const detail =
          err instanceof ApiError && err.fields
            ? err.fields.form ?? err.fields.spec ?? err.message
            : errorMessage(err, `Could not save ${name}.`);
        toast.error(detail);
      },
    });
  }, [current, resolving, save, canOperate, profiles, name, form.data?.project, toast]);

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
    const nextFloor = profiles.find((profile) => profile.name === nextProfile)?.floor_mib;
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
      if (copyTimerRef.current !== null) window.clearTimeout(copyTimerRef.current);
      copyTimerRef.current = window.setTimeout(() => {
        copyTimerRef.current = null;
        setCopiedYaml(false);
      }, 1600);
    } catch {
      // Clipboard access can be unavailable in restricted contexts.
    }
  };

  return {
    form,
    presets,
    save,
    canOperate,
    current,
    dirty,
    isMac,
    patch,
    handleDiscard,
    profiles,
    floor,
    existingDeployments,
    linkCandidates,
    sectionDirty,
    yamlDiffPreview,
    fieldErrors,
    submitForm,
    onProfileChange,
    handleCopyYaml,
    copiedYaml,
    resolving,
    parsedCurrentMem: current ? parseMemMib(current.mem) : null,
    saving: resolving || save.isPending,
  };
}
