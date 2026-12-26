import { useRef, useState } from "react";
import { useNavigate } from "@tanstack/react-router";

import { api, ApiError, type ImportNotice } from "../../api/client";
import { useCreateDeployment, useDeployForm, useImportCompose, useSession } from "../../api/hooks";
import { isPinnedImage, NAME_RE, validateAppFields } from "@/lib/app-rules";
import { membersToComposeYaml } from "@/lib/compose-export";
import { useUnsavedGuard } from "@/lib/use-unsaved-guard";
import { allocateMemberId, blankForm, type MemberForm } from "../../routes/member-form";

export function parseMemberErrors(fields: Record<string, string>): Record<number, Record<string, string>> {
  const map: Record<number, Record<string, string>> = {};
  for (const [key, msg] of Object.entries(fields)) {
    const match = key.match(/^members\[(\d+)\]\.(.+)$/);
    if (!match) continue;
    const idx = Number(match[1]);
    const fieldKey = match[2];
    if (!fieldKey) continue;
    map[idx] ??= {};
    map[idx][fieldKey] = msg;
  }
  return map;
}

export function useDeployWizard() {
  const session = useSession();
  const canOperate = Boolean(session.data?.can_operate);
  const form = useDeployForm(canOperate);
  const create = useCreateDeployment();
  const importCompose = useImportCompose();
  const navigate = useNavigate();

  const [deployment, setDeployment] = useState("");
  const [members, setMembers] = useState<MemberForm[] | null>(null);
  const [active, setActive] = useState(0);
  const [step, setStep] = useState<1 | 2 | 3>(1);
  const [step2Mode, setStep2Mode] = useState<"form" | "compose">("form");
  const [composeYaml, setComposeYaml] = useState("");
  const [composeDirty, setComposeDirty] = useState(false);
  const [formDirtySinceCompose, setFormDirtySinceCompose] = useState(false);
  const [composeErrors, setComposeErrors] = useState<ImportNotice[]>([]);
  const [importBanner, setImportBanner] = useState<{ count: number; warnings: ImportNotice[] } | null>(null);
  const [showErrors, setShowErrors] = useState(false);
  const [resolving, setResolving] = useState(false);
  const [clientFieldProblems, setClientFieldProblems] = useState<Record<string, string>>({});
  const submittedRef = useRef(false);

  const serverError = create.error instanceof ApiError ? create.error : null;
  const readOnly = Boolean(session.data && !session.data.can_operate);
  const usedPortsFromSpec = form.data?.used_ports ?? [];

  const rows = members ?? (form.data ? [blankForm(form.data.blank, usedPortsFromSpec)] : []);
  const dirty =
    deployment.length > 0 ||
    composeYaml.trim().length > 0 ||
    rows.some((m) => m.name.trim() !== "" || m.image.trim() !== "" || m.env_text.trim() !== "");
  useUnsavedGuard(dirty, undefined, submittedRef);

  const nameValid = NAME_RE.test(deployment);
  const filledEntries = rows
    .map((member, index) => ({ member, index }))
    .filter(({ member }) => member.name.trim().length > 0);
  const filled = filledEntries.map(({ member }) => member);
  const canReview = nameValid && filled.length > 0;
  const safeActive = Math.min(active, Math.max(0, rows.length - 1));

  // Map server payload indices (against filledEntries) back to row indices.
  const combinedFields: Record<string, string> = {};
  for (const [key, msg] of Object.entries(serverError?.fields ?? {})) {
    const match = key.match(/^members\[(\d+)\]\.(.+)$/);
    if (match) {
      const payloadIdx = Number(match[1]);
      const mappedRowIdx = filledEntries[payloadIdx]?.index ?? payloadIdx;
      combinedFields[`members[${mappedRowIdx}].${match[2]}`] = msg;
    } else {
      combinedFields[key] = msg;
    }
  }
  Object.assign(combinedFields, clientFieldProblems);

  const serverByIndex = parseMemberErrors(combinedFields);
  const profiles = form.data?.profiles ?? [];

  const errorsByIndex: Record<number, Record<string, string>> = {};
  rows.forEach((row, index) => {
    const serverErrs = serverByIndex[index] ?? {};
    const clientErrs = showErrors && row.name.trim().length > 0 ? validateAppFields(row, profiles) : {};
    errorsByIndex[index] = { ...clientErrs, ...serverErrs };
  });

  const memberProblems = Object.entries(combinedFields).filter(([key]) => key.startsWith("members["));
  const allProblems = Object.entries(combinedFields);

  const allUsedPorts = [
    ...usedPortsFromSpec,
    ...rows.map((r) => Number(r.port)).filter((p) => Number.isInteger(p) && p > 0),
  ];

  const linkCandidatesFor = (index: number) => {
    const siblings = rows
      .filter((_, at) => at !== index)
      .map((r) => r.name.trim())
      .filter(Boolean);
    const sameDeploy = (form.data?.existing_apps ?? [])
      .filter((a) => a.deployment === deployment)
      .map((a) => a.name);
    return [...new Set([...siblings, ...sameDeploy])].sort();
  };

  const removeMember = (index: number) => {
    const nextRows = rows.filter((_, at) => at !== index);
    setMembers(nextRows);
    setFormDirtySinceCompose(true);
    setActive((current) => (current > index ? current - 1 : Math.min(current, nextRows.length - 1)));
  };

  const parseComposeIntoForm = async (): Promise<MemberForm[] | null> => {
    setComposeErrors([]);
    try {
      const result = await importCompose.mutateAsync({ yaml: composeYaml, deployment });
      if (result.errors.length > 0) {
        setComposeErrors(result.errors);
        return null;
      }
      const nextRows: MemberForm[] = result.members.map((m) => ({
        _id: allocateMemberId(),
        name: m.name,
        kind: m.kind,
        health: m.health,
        links: m.links,
        deployment,
        profile: m.profile,
        image: m.image,
        port: m.port,
        target_port: m.target_port,
        command: m.command,
        mem: m.mem,
        cpu: m.cpu,
        idle_timeout: m.idle_timeout,
        cold_start_budget: m.cold_start_budget,
        health_path: m.health_path,
        env_file: m.env_text.trim().length > 0,
        volumes: m.volumes,
        backup_hour: "",
        backup_keep: "",
        env_text: m.env_text,
        expose_route: m.expose_route,
        route_host: m.route_host,
      }));
      setMembers(nextRows);
      setActive(0);
      setComposeDirty(false);
      setFormDirtySinceCompose(false);
      setImportBanner({ count: nextRows.length, warnings: result.warnings });
      return nextRows;
    } catch (err) {
      const msg = err instanceof ApiError ? err.message : "Could not parse Compose YAML.";
      setComposeErrors([{ message: msg }]);
      return null;
    }
  };

  const handleModeChange = async (next: "form" | "compose") => {
    if (next === step2Mode) return;
    if (next === "compose") {
      if ((!composeYaml.trim() || formDirtySinceCompose) && filled.length > 0) {
        setComposeYaml(membersToComposeYaml(deployment, rows, form.data?.dns_suffix ?? ""));
        setComposeDirty(false);
        setFormDirtySinceCompose(false);
      }
      setComposeErrors([]);
      setStep2Mode("compose");
      return;
    }
    if (composeYaml.trim() && composeDirty) {
      const parsed = await parseComposeIntoForm();
      if (!parsed) return;
    }
    setStep2Mode("form");
  };

  const tryReview = async () => {
    if (step === 2 && step2Mode === "compose") {
      if (!composeDirty && formDirtySinceCompose) {
        setStep2Mode("form");
      } else {
        const parsed = await parseComposeIntoForm();
        if (!parsed || parsed.length === 0) return;
        setStep2Mode("form");
        setShowErrors(true);
        for (let idx = 0; idx < parsed.length; idx += 1) {
          const errs = validateAppFields(parsed[idx]!, profiles);
          if (Object.keys(errs).length > 0) {
            setActive(idx);
            return;
          }
        }
        setStep(3);
        return;
      }
    }
    setShowErrors(true);
    for (const { member, index } of filledEntries) {
      const errs = validateAppFields(member, profiles);
      if (Object.keys(errs).length > 0) {
        setActive(index);
        return;
      }
    }
    setStep(3);
  };

  const deploy = async () => {
    if (resolving || create.isPending) return;
    setClientFieldProblems({});
    setResolving(true);
    try {
      const resolvedMembers = [...rows];
      const toResolve = filledEntries.filter(({ index }) => {
        const current = resolvedMembers[index];
        return current && !isPinnedImage(current.image);
      });
      if (toResolve.length > 0) {
        const results = await Promise.allSettled(
          toResolve.map(async ({ index }) => {
            const current = resolvedMembers[index]!;
            const res = await api.resolveImage(current.image.trim());
            return { index, pinned: res.pinned };
          }),
        );
        let firstFailure: { index: number; message: string } | null = null;
        results.forEach((result, pos) => {
          const targetIndex = toResolve[pos]!.index;
          if (result.status === "fulfilled") {
            const cur = resolvedMembers[result.value.index];
            if (cur) resolvedMembers[result.value.index] = { ...cur, image: result.value.pinned };
          } else if (!firstFailure) {
            const err = result.reason;
            const msg = err instanceof ApiError ? err.message : "Could not resolve image digest.";
            firstFailure = { index: targetIndex, message: msg };
          }
        });
        setMembers(resolvedMembers);
        if (firstFailure) {
          const fail = firstFailure as { index: number; message: string };
          setClientFieldProblems({
            [`members[${fail.index}].image`]: `${fail.message} Paste a repo:tag@sha256:... reference or add registry credentials.`,
          });
          setShowErrors(true);
          setActive(fail.index);
          setStep(2);
          return;
        }
      }

      const payloadMembers = filledEntries.map(({ member, index }) => {
        const m = resolvedMembers[index] ?? member;
        return {
          form: {
            name: m.name.trim(),
            kind: m.kind,
            health: m.health,
            links: m.links,
            deployment,
            profile: m.profile,
            image: m.image.trim(),
            port: m.port.trim(),
            target_port: m.target_port.trim(),
            command: m.command.trim(),
            mem: m.mem.trim(),
            cpu: m.cpu.trim(),
            idle_timeout: m.idle_timeout.trim(),
            cold_start_budget: m.cold_start_budget.trim(),
            health_path: m.health_path.trim(),
            env_file: m.env_text.trim().length > 0,
            volumes: m.volumes,
            backup_hour: m.backup_hour.trim(),
            backup_keep: m.backup_keep.trim(),
          },
          env_text: m.env_text,
        };
      });

      const routesPayload = filledEntries
        .map(({ member, index }) => resolvedMembers[index] ?? member)
        .filter((m) => m.kind === "web" && m.expose_route)
        .map((m) => ({
          name: m.name.trim(),
          ...(m.route_host.trim() ? { host: m.route_host.trim() } : {}),
        }));

      const result = await create.mutateAsync({ deployment, members: payloadMembers, routes: routesPayload });
      submittedRef.current = true;
      void navigate({ to: "/apps", hash: `deploy-${result.deployment}` });
    } catch (err) {
      if (err instanceof ApiError) {
        const parsed = parseMemberErrors(err.fields);
        const firstPayloadIdx = Object.keys(parsed).map(Number)[0];
        if (firstPayloadIdx !== undefined) {
          setShowErrors(true);
          setActive(filledEntries[firstPayloadIdx]?.index ?? firstPayloadIdx);
        }
      }
    } finally {
      setResolving(false);
    }
  };

  return {
    session,
    form,
    create,
    importCompose,
    deployment,
    setDeployment,
    rows,
    setMembers,
    active: safeActive,
    setActive,
    step,
    setStep,
    step2Mode,
    composeYaml,
    setComposeYaml,
    setComposeDirty,
    setFormDirtySinceCompose,
    composeErrors,
    setComposeErrors,
    importBanner,
    setImportBanner,
    resolving,
    setClientFieldProblems,
    serverError,
    readOnly,
    usedPortsFromSpec,
    allUsedPorts,
    profiles,
    errorsByIndex,
    memberProblems,
    allProblems,
    nameValid,
    filledEntries,
    filled,
    canReview,
    linkCandidatesFor,
    removeMember,
    handleModeChange,
    tryReview,
    deploy,
  };
}
