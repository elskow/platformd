import type { MemberForm, MemberPatch } from "./member-form";
import { ImageField } from "@/components/app-form/ImageField";
import { MemberDisclosures } from "@/components/deploy-wizard/MemberDisclosures";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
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
  dnsSuffix,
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
  dnsSuffix: string;
  profiles: { name: string; label: string; floor_mib: number }[];
  kinds: string[];
  usedPorts: number[];
  linkCandidates: string[];
  errors: Record<string, string>;
  onChange: (patch: MemberPatch) => void;
}) {
  if (!active) return null;

  const floor = profiles.find((profile) => profile.name === member.profile)?.floor_mib;
  const allowedHealths = allowedHealthsForKind(member.kind);
  const portHint = member.kind === "web" ? "Managed port 8100–8199" : "Container port outside 8100–8199";
  const defaultHost = `${member.name.trim() || `app-${index + 1}`}${dnsSuffix ? `.${dnsSuffix}` : ""}`;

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

      <div className={`grid gap-4 [@media(max-width:820px)]:grid-cols-1 ${member.kind === "web" ? "grid-cols-[12rem_minmax(0,1fr)]" : "grid-cols-1"}`}>
        {member.kind === "web" ? (
          <div className="flex flex-col gap-1.5">
            <Label htmlFor={`member-${index}-target-port`} className="text-[12px] font-medium text-fg-2">
              Container port
            </Label>
            <Input
              id={`member-${index}-target-port`}
              value={member.target_port}
              inputMode="numeric"
              placeholder={
                Number(member.port) >= 8100 && Number(member.port) <= 8199
                  ? `${Number(member.port) + 1000} (default)`
                  : "e.g. 3000"
              }
              aria-invalid={errors.target_port ? true : undefined}
              onChange={(event) => onChange({ target_port: event.target.value })}
              className="h-8 bg-bg font-mono text-[12.5px] tabular-nums aria-[invalid=true]:border-red"
            />
            {errors.target_port ? (
              <p className="m-0 text-[12px] text-red">{errors.target_port}</p>
            ) : (
              <p className="m-0 text-[11.5px] text-muted">Optional fixed port inside container</p>
            )}
          </div>
        ) : null}

        <div className="flex flex-col gap-1.5">
          <Label htmlFor={`member-${index}-command`} className="text-[12px] font-medium text-fg-2">
            Command
          </Label>
          <Input
            id={`member-${index}-command`}
            value={member.command}
            spellCheck={false}
            autoComplete="off"
            placeholder="Optional override, e.g. redis-server --appendonly yes"
            aria-invalid={errors.command ? true : undefined}
            onChange={(event) => onChange({ command: event.target.value })}
            className="h-8 bg-bg font-mono text-[12.5px] aria-[invalid=true]:border-red"
          />
          {errors.command ? <p className="m-0 text-[12px] text-red">{errors.command}</p> : null}
        </div>
      </div>

      {member.kind === "web" ? (
        <div className="grid grid-cols-[auto_minmax(0,1fr)] items-center gap-3 rounded-control border border-border bg-surface-2/30 px-3 py-2 [@media(max-width:720px)]:grid-cols-1">
          <label
            htmlFor={`member-${index}-route-toggle`}
            className="flex cursor-pointer items-center gap-2 text-[12.5px] font-medium text-fg-2 select-none"
          >
            <Checkbox
              id={`member-${index}-route-toggle`}
              checked={member.expose_route}
              onCheckedChange={(checked) => onChange({ expose_route: checked === true })}
            />
            <span>Expose public HTTPS route</span>
          </label>
          {member.expose_route ? (
            <Input
              id={`member-${index}-route-host`}
              aria-label="Custom route hostname (optional)"
              placeholder={`Default: ${defaultHost}`}
              value={member.route_host}
              spellCheck={false}
              autoComplete="off"
              onChange={(event) => onChange({ route_host: event.target.value })}
              className="h-7.5 bg-bg font-mono text-[12px]"
            />
          ) : (
            <span className="text-[12px] text-muted">Internal only, add a route later from Apps if needed.</span>
          )}
        </div>
      ) : null}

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

      <MemberDisclosures
        member={member}
        index={index}
        linkCandidates={linkCandidates}
        errors={errors}
        onChange={onChange}
      />
    </div>
  );
}
