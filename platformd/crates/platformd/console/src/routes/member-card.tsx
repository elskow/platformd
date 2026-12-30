import type { MemberForm, MemberPatch } from "./member-form";
import { ImageField } from "@/components/app-form/ImageField";
import { MemberDisclosures } from "@/components/deploy-wizard/MemberDisclosures";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import {
  allowedHealthsForKind,
  defaultHealthForKind,
  KIND_DESCRIPTIONS,
  MIN_MEM_MIB,
  parseMemMib,
} from "@/lib/app-rules";
import { MEMORY_PRESETS } from "@/lib/app-yaml";

export function MemberCard({
  member,
  index,
  active,
  dnsSuffix,
  kinds,
  linkCandidates,
  errors,
  onChange,
}: {
  member: MemberForm;
  index: number;
  active: boolean;
  dnsSuffix: string;
  kinds: string[];
  linkCandidates: string[];
  errors: Record<string, string>;
  onChange: (patch: MemberPatch) => void;
}) {
  if (!active) return null;

  const allowedHealths = allowedHealthsForKind(member.kind);
  const defaultHost = `${member.name.trim() || `app-${index + 1}`}${dnsSuffix ? `.${dnsSuffix}` : ""}`;
  const parsedMem = parseMemMib(member.mem);

  const onKindChange = (nextKind: string) => {
    const nextPort = nextKind === "job" ? "" : member.port;
    const nextHealth = defaultHealthForKind(nextKind, nextPort);
    onChange({ kind: nextKind, health: nextHealth, port: nextPort });
  };

  return (
    <div className="flex flex-col gap-4 p-4">
      <div className={`grid gap-4 [@media(max-width:820px)]:grid-cols-1 ${member.kind === "job" ? "grid-cols-2" : "grid-cols-3"}`}>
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
            className="h-8 bg-bg font-mono text-[13px] aria-[invalid=true]:border-red"
          />
          {errors.name ? <p className="m-0 text-[12px] text-red">{errors.name}</p> : null}
        </div>

        <div className="flex flex-col gap-1.5">
          <Label htmlFor={`member-${index}-kind`} className="text-[12px] font-medium text-fg-2">
            Kind
          </Label>
          <Select value={member.kind} onValueChange={onKindChange}>
            <SelectTrigger id={`member-${index}-kind`} className="h-8 w-full bg-bg text-[13px]">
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

        {member.kind !== "job" ? (
          <div className="flex flex-col gap-1.5">
            <Label htmlFor={`member-${index}-port`} className="text-[12px] font-medium text-fg-2">
              Container port
            </Label>
            <Input
              id={`member-${index}-port`}
              value={member.port}
              inputMode="numeric"
              placeholder={member.kind === "web" ? "8080 (default)" : "5432"}
              aria-invalid={errors.port ? true : undefined}
              onChange={(event) => {
                const nextPort = event.target.value;
                if (member.kind === "service") {
                  onChange({ port: nextPort, health: defaultHealthForKind("service", nextPort) });
                } else {
                  onChange({ port: nextPort });
                }
              }}
              className="h-8 bg-bg font-mono text-[13px] tabular-nums aria-[invalid=true]:border-red"
            />
            {errors.port ? (
              <p className="m-0 text-[12px] text-red">{errors.port}</p>
            ) : (
              <p className="m-0 text-[12px] text-muted">
                {member.kind === "web"
                  ? "Leave blank if your app listens on $PORT (8080)."
                  : "Internal port on the shared network (e.g. 5432)."}
              </p>
            )}
          </div>
        ) : null}
      </div>

      <ImageField
        id={`member-${index}-image`}
        value={member.image}
        error={errors.image}
        onChange={(image) => onChange({ image })}
      />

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
          className="h-8 bg-bg font-mono text-[13px] aria-[invalid=true]:border-red"
        />
        {errors.command ? <p className="m-0 text-[12px] text-red">{errors.command}</p> : null}
      </div>

      {member.kind === "web" ? (
        <div className="grid grid-cols-[auto_minmax(0,1fr)] items-center gap-3 rounded-control border border-border bg-surface-2/30 px-3 py-2 [@media(max-width:820px)]:grid-cols-1">
          <label
            htmlFor={`member-${index}-route-toggle`}
            className="flex cursor-pointer items-center gap-2 text-[13px] font-medium text-fg-2 select-none"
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

      <div className="grid grid-cols-3 gap-4 border-t border-border/60 pt-4 [@media(max-width:820px)]:grid-cols-1">
        <div className="flex flex-col gap-1.5">
          <div className="flex items-baseline justify-between gap-2">
            <Label htmlFor={`member-${index}-mem`} className="text-[12px] font-medium text-fg-2">
              Memory
            </Label>
            <span className="font-mono text-[12px] tabular-nums text-faint">min {MIN_MEM_MIB} MiB</span>
          </div>
          <Input
            id={`member-${index}-mem`}
            value={member.mem}
            placeholder="128MiB"
            aria-invalid={errors.mem ? true : undefined}
            onChange={(event) => onChange({ mem: event.target.value })}
            className="h-8 bg-bg font-mono text-[13px] tabular-nums aria-[invalid=true]:border-red"
          />
          <div className="flex flex-wrap items-center gap-1 pt-0.5">
            {MEMORY_PRESETS.map((preset) => {
              const isActive = parsedMem === preset.mib;
              return (
                <Button
                  key={preset.label}
                  type="button"
                  size="xs"
                  variant={isActive ? "default" : "ghost"}
                  onClick={() => onChange({ mem: preset.label })}
                  className={`font-mono ${isActive ? "border-fg-2/40 bg-surface-2 text-fg" : "border-border text-muted"}`}
                >
                  {preset.label}
                </Button>
              );
            })}
          </div>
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
            <SelectTrigger id={`member-${index}-health`} className="h-8 w-full bg-bg text-[13px]">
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
              className="h-8 bg-bg font-mono text-[13px] aria-[invalid=true]:border-red"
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
