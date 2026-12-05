import { useState } from "react";
import { ChevronDown, ChevronRight } from "lucide-react";

import type { MemberForm, MemberPatch } from "./member-form";
import { ImageField } from "@/components/app-form/ImageField";
import { LinkPicker } from "@/components/app-form/LinkPicker";
import { StorageBackupFields } from "@/components/app-form/StorageBackupFields";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Textarea } from "@/components/ui/textarea";
import {
  allowedHealthsForKind,
  KIND_DESCRIPTIONS,
  parseMemMib,
  pickFreeManagedPort,
  pickFreeNativePort,
} from "@/lib/app-rules";

export function MemberCard({
  member,
  index,
  active,
  profiles,
  kinds,
  usedPorts,
  linkCandidates,
  errors,
  onChange,
}: {
  member: MemberForm;
  index: number;
  active: boolean;
  profiles: { name: string; label: string; floor_mib: number }[];
  kinds: string[];
  usedPorts: number[];
  linkCandidates: string[];
  errors: Record<string, string>;
  onChange: (patch: MemberPatch) => void;
}) {
  const [secretsOpen, setSecretsOpen] = useState(false);
  const [storageOpen, setStorageOpen] = useState(false);
  const [advancedOpen, setAdvancedOpen] = useState(false);

  if (!active) return null;

  const floor = profiles.find((profile) => profile.name === member.profile)?.floor_mib;
  const allowedHealths = allowedHealthsForKind(member.kind);
  const portHint =
    member.kind === "web" ? "Managed port 8100–8199" : "Container port outside 8100–8199";

  const onKindChange = (nextKind: string) => {
    const validHealths = allowedHealthsForKind(nextKind);
    const nextHealth = validHealths.includes(member.health) ? member.health : validHealths[0];
    const currentPort = Number(member.port.trim());
    const inManaged = currentPort >= 8100 && currentPort <= 8199;
    let nextPort = member.port;
    if (nextKind === "web" && !inManaged) {
      nextPort = pickFreeManagedPort(usedPorts);
    } else if (nextKind !== "web" && (inManaged || !Number.isInteger(currentPort) || currentPort <= 0)) {
      nextPort = pickFreeNativePort(usedPorts, nextKind);
    }
    onChange({ kind: nextKind, health: nextHealth, port: nextPort });
  };

  const onProfileChange = (nextProfile: string) => {
    const nextFloor = profiles.find((profile) => profile.name === nextProfile)?.floor_mib;
    const currentMem = parseMemMib(member.mem);
    if (nextFloor && (currentMem === null || currentMem < nextFloor)) {
      onChange({ profile: nextProfile, mem: `${nextFloor}MiB` });
    } else {
      onChange({ profile: nextProfile });
    }
  };

  const hasStorageError = Boolean(errors.volumes || errors.backup_hour || errors.backup_keep);
  const hasAdvancedError = Boolean(errors.cpu || errors.idle_timeout || errors.cold_start_budget || errors.links);

  return (
    <div className="flex flex-col gap-4 p-4">
      <div className="grid grid-cols-3 gap-4 [@media(max-width:820px)]:grid-cols-1">
        <div className="flex flex-col gap-1.5">
          <Label htmlFor={`member-${index}-name`} className="text-[12px] font-medium text-fg-2">
            Name
          </Label>
          <Input
            id={`member-${index}-name`}
            value={member.name}
            autoComplete="off"
            spellCheck={false}
            placeholder="shop-web"
            aria-invalid={errors.name ? true : undefined}
            onChange={(event) => onChange({ name: event.target.value.trim().toLowerCase() })}
            className="h-8 bg-bg font-mono text-[12.5px] aria-[invalid=true]:border-red"
          />
          {errors.name ? <p className="m-0 text-[12px] text-red">{errors.name}</p> : null}
        </div>

        <div className="flex flex-col gap-1.5">
          <Label htmlFor={`member-${index}-kind`} className="text-[12px] font-medium text-fg-2">
            Kind
          </Label>
          <Select value={member.kind} onValueChange={onKindChange}>
            <SelectTrigger id={`member-${index}-kind`} className="h-8 w-full bg-bg text-[12.5px]">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {kinds.map((kind) => (
                <SelectItem key={kind} value={kind}>
                  {kind}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          <p className="m-0 text-[12px] text-muted">{KIND_DESCRIPTIONS[member.kind]}</p>
        </div>

        <div className="flex flex-col gap-1.5">
          <Label htmlFor={`member-${index}-port`} className="text-[12px] font-medium text-fg-2">
            Port
          </Label>
          <Input
            id={`member-${index}-port`}
            value={member.port}
            inputMode="numeric"
            placeholder={member.kind === "web" ? "8100" : "5432"}
            aria-invalid={errors.port ? true : undefined}
            onChange={(event) => onChange({ port: event.target.value })}
            className="h-8 bg-bg font-mono text-[12.5px] tabular-nums aria-[invalid=true]:border-red"
          />
          {errors.port ? (
            <p className="m-0 text-[12px] text-red">{errors.port}</p>
          ) : (
            <p className="m-0 text-[12px] text-muted">{portHint}</p>
          )}
        </div>
      </div>

      <ImageField
        id={`member-${index}-image`}
        value={member.image}
        error={errors.image}
        onChange={(image) => onChange({ image })}
      />

      <div className="grid grid-cols-4 gap-4 border-t border-border/60 pt-4 [@media(max-width:820px)]:grid-cols-1">
        <div className="flex flex-col gap-1.5">
          <Label htmlFor={`member-${index}-profile`} className="text-[12px] font-medium text-fg-2">
            Profile
          </Label>
          <Select value={member.profile} onValueChange={onProfileChange}>
            <SelectTrigger id={`member-${index}-profile`} className="h-8 w-full bg-bg text-[12.5px]">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {profiles.map((profile) => (
                <SelectItem key={profile.name} value={profile.name}>
                  <span className="flex w-full items-center justify-between gap-4">
                    <span>{profile.label}</span>
                    <span className="font-mono text-[11px] tabular-nums text-faint">{profile.floor_mib} MiB</span>
                  </span>
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>

        <div className="flex flex-col gap-1.5">
          <div className="flex items-baseline justify-between gap-2">
            <Label htmlFor={`member-${index}-mem`} className="text-[12px] font-medium text-fg-2">
              Memory
            </Label>
            {floor ? <span className="font-mono text-[11.5px] tabular-nums text-faint">min {floor} MiB</span> : null}
          </div>
          <Input
            id={`member-${index}-mem`}
            value={member.mem}
            placeholder={floor ? `${floor}MiB` : "256MiB"}
            aria-invalid={errors.mem ? true : undefined}
            onChange={(event) => onChange({ mem: event.target.value })}
            className="h-8 bg-bg font-mono text-[12.5px] tabular-nums aria-[invalid=true]:border-red"
          />
          {errors.mem ? <p className="m-0 text-[12px] text-red">{errors.mem}</p> : null}
        </div>

        <div className="flex flex-col gap-1.5">
          <Label htmlFor={`member-${index}-health`} className="text-[12px] font-medium text-fg-2">
            Health check
          </Label>
          <Select
            value={member.health}
            disabled={allowedHealths.length === 1}
            onValueChange={(health) => onChange({ health })}
          >
            <SelectTrigger id={`member-${index}-health`} className="h-8 w-full bg-bg text-[12.5px]">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {allowedHealths.map((health) => (
                <SelectItem key={health} value={health}>
                  {health}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          {errors.health ? <p className="m-0 text-[12px] text-red">{errors.health}</p> : null}
        </div>

        {member.health === "http" ? (
          <div className="flex flex-col gap-1.5">
            <Label htmlFor={`member-${index}-health-path`} className="text-[12px] font-medium text-fg-2">
              Health path
            </Label>
            <Input
              id={`member-${index}-health-path`}
              value={member.health_path}
              placeholder="/healthz"
              aria-invalid={errors.health_path ? true : undefined}
              onChange={(event) => onChange({ health_path: event.target.value })}
              className="h-8 bg-bg font-mono text-[12.5px] aria-[invalid=true]:border-red"
            />
            {errors.health_path ? <p className="m-0 text-[12px] text-red">{errors.health_path}</p> : null}
          </div>
        ) : (
          <div className="flex flex-col justify-center">
            <span className="text-[12px] text-muted">
              {member.health === "tcp"
                ? `Probes TCP connectivity on :${member.port || "port"}.`
                : "No health probe configured."}
            </span>
          </div>
        )}
      </div>

      <div className="flex flex-col divide-y divide-border rounded-control border border-border bg-surface-2/20">
        <div>
          <button
            type="button"
            aria-expanded={secretsOpen}
            onClick={() => setSecretsOpen((open) => !open)}
            className="flex w-full cursor-pointer items-center justify-between px-3 py-2 text-left text-[12.5px] font-medium text-fg-2 hover:text-fg"
          >
            <span>
              Environment secrets {member.env_text.trim() ? "(configured)" : "(optional)"}
            </span>
            {secretsOpen ? <ChevronDown className="size-4" /> : <ChevronRight className="size-4" />}
          </button>
          {secretsOpen ? (
            <div className="border-t border-border p-3">
              <Label htmlFor={`member-${index}-env`} className="mb-1.5 block text-[12px] text-muted">
                KEY=value, one per line
              </Label>
              <Textarea
                id={`member-${index}-env`}
                rows={4}
                spellCheck={false}
                placeholder={"DATABASE_URL=postgres://shop-db:5432/app\nPORT=8080"}
                value={member.env_text}
                onChange={(event) => onChange({ env_text: event.target.value })}
                className="bg-bg font-mono text-[12px]"
              />
            </div>
          ) : null}
        </div>

        <div>
          <button
            type="button"
            aria-expanded={storageOpen || hasStorageError}
            onClick={() => setStorageOpen((open) => !open)}
            className="flex w-full cursor-pointer items-center justify-between px-3 py-2 text-left text-[12.5px] font-medium text-fg-2 hover:text-fg"
          >
            <span>
              Storage &amp; backups{" "}
              {member.volumes.length > 0 || member.backup_hour ? "(configured)" : "(optional)"}
            </span>
            {storageOpen || hasStorageError ? (
              <ChevronDown className="size-4" />
            ) : (
              <ChevronRight className="size-4" />
            )}
          </button>
          {storageOpen || hasStorageError ? (
            <div className="border-t border-border p-3">
              <StorageBackupFields
                idPrefix={`member-${index}`}
                volumes={member.volumes}
                backupHour={member.backup_hour}
                backupKeep={member.backup_keep}
                volumeError={errors.volumes}
                hourError={errors.backup_hour}
                keepError={errors.backup_keep}
                onVolumesChange={(volumes) => onChange({ volumes })}
                onBackupChange={(patch) => onChange(patch)}
              />
            </div>
          ) : null}
        </div>

        <div>
          <button
            type="button"
            aria-expanded={advancedOpen || hasAdvancedError}
            onClick={() => setAdvancedOpen((open) => !open)}
            className="flex w-full cursor-pointer items-center justify-between px-3 py-2 text-left text-[12.5px] font-medium text-fg-2 hover:text-fg"
          >
            <span>Resources, sleep timers &amp; links (optional)</span>
            {advancedOpen || hasAdvancedError ? (
              <ChevronDown className="size-4" />
            ) : (
              <ChevronRight className="size-4" />
            )}
          </button>
          {advancedOpen || hasAdvancedError ? (
            <div className="grid grid-cols-3 gap-4 border-t border-border p-3 [@media(max-width:820px)]:grid-cols-1">
              <div className="flex flex-col gap-1.5">
                <Label htmlFor={`member-${index}-cpu`} className="text-[12px] font-medium text-fg-2">
                  CPU cores
                </Label>
                <Input
                  id={`member-${index}-cpu`}
                  value={member.cpu}
                  placeholder="0.25"
                  aria-invalid={errors.cpu ? true : undefined}
                  onChange={(event) => onChange({ cpu: event.target.value })}
                  className="h-8 bg-bg font-mono text-[12.5px] aria-[invalid=true]:border-red"
                />
                {errors.cpu ? <p className="m-0 text-[12px] text-red">{errors.cpu}</p> : null}
              </div>

              <div className="flex flex-col gap-1.5">
                <Label htmlFor={`member-${index}-idle`} className="text-[12px] font-medium text-fg-2">
                  Idle timeout
                </Label>
                <Input
                  id={`member-${index}-idle`}
                  value={member.idle_timeout}
                  placeholder="10m"
                  aria-invalid={errors.idle_timeout ? true : undefined}
                  onChange={(event) => onChange({ idle_timeout: event.target.value })}
                  className="h-8 bg-bg font-mono text-[12.5px] aria-[invalid=true]:border-red"
                />
                {errors.idle_timeout ? <p className="m-0 text-[12px] text-red">{errors.idle_timeout}</p> : null}
              </div>

              <div className="flex flex-col gap-1.5">
                <Label htmlFor={`member-${index}-cold`} className="text-[12px] font-medium text-fg-2">
                  Cold start budget
                </Label>
                <Input
                  id={`member-${index}-cold`}
                  value={member.cold_start_budget}
                  placeholder="15s"
                  aria-invalid={errors.cold_start_budget ? true : undefined}
                  onChange={(event) => onChange({ cold_start_budget: event.target.value })}
                  className="h-8 bg-bg font-mono text-[12.5px] aria-[invalid=true]:border-red"
                />
                {errors.cold_start_budget ? (
                  <p className="m-0 text-[12px] text-red">{errors.cold_start_budget}</p>
                ) : null}
              </div>

              <LinkPicker
                id={`member-${index}-links`}
                value={member.links}
                candidates={linkCandidates}
                error={errors.links}
                onChange={(links) => onChange({ links })}
              />
            </div>
          ) : null}
        </div>
      </div>
    </div>
  );
}
