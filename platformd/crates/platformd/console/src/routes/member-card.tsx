import type { MemberForm, MemberPatch } from "./member-form";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";

export function MemberCard({
  member,
  index,
  active,
  profiles,
  kinds,
  healths,
  onChange,
}: {
  member: MemberForm;
  index: number;
  active: boolean;
  profiles: { name: string; floor_mib: number }[];
  kinds: string[];
  healths: string[];
  onChange: (patch: MemberPatch) => void;
}) {
  if (!active) return null;

  const floor = profiles.find((profile) => profile.name === member.profile)?.floor_mib;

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
            placeholder="shop-web"
            onChange={(event) => onChange({ name: event.target.value })}
            className="h-8 bg-bg font-mono text-[12.5px]"
          />
        </div>

        <div className="flex flex-col gap-1.5">
          <Label htmlFor={`member-${index}-kind`} className="text-[12px] font-medium text-fg-2">
            Kind
          </Label>
          <Select value={member.kind} onValueChange={(kind) => onChange({ kind })}>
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
        </div>

        <div className="flex flex-col gap-1.5">
          <Label htmlFor={`member-${index}-port`} className="text-[12px] font-medium text-fg-2">
            Port
          </Label>
          <Input
            id={`member-${index}-port`}
            value={member.port}
            inputMode="numeric"
            placeholder="8101"
            onChange={(event) => onChange({ port: event.target.value })}
            className="h-8 bg-bg font-mono text-[12.5px] tabular-nums"
          />
        </div>
      </div>

      <div className="flex flex-col gap-1.5">
        <Label htmlFor={`member-${index}-image`} className="text-[12px] font-medium text-fg-2">
          Image
        </Label>
        <Input
          id={`member-${index}-image`}
          value={member.image}
          placeholder="registry/app:tag@sha256:..."
          onChange={(event) => onChange({ image: event.target.value })}
          className="h-8 bg-bg font-mono text-[12.5px]"
        />
      </div>

      <div className="grid grid-cols-4 gap-4 border-t border-border/60 pt-4 [@media(max-width:820px)]:grid-cols-1">
        <div className="flex flex-col gap-1.5">
          <Label htmlFor={`member-${index}-profile`} className="text-[12px] font-medium text-fg-2">
            Profile
          </Label>
          <Select
            value={member.profile}
            onValueChange={(next) => {
              const nextFloor = profiles.find((profile) => profile.name === next)?.floor_mib;
              onChange(nextFloor ? { profile: next, mem: `${nextFloor}MiB` } : { profile: next });
            }}
          >
            <SelectTrigger id={`member-${index}-profile`} className="h-8 w-full bg-bg text-[12.5px]">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {profiles.map((profile) => (
                <SelectItem key={profile.name} value={profile.name}>
                  <span className="flex w-full items-center justify-between gap-4">
                    <span>{profile.name}</span>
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
            {floor ? <span className="font-mono text-[11px] tabular-nums text-faint">min {floor} MiB</span> : null}
          </div>
          <Input
            id={`member-${index}-mem`}
            value={member.mem}
            placeholder={floor ? `${floor}MiB` : "256MiB"}
            onChange={(event) => onChange({ mem: event.target.value })}
            className="h-8 bg-bg font-mono text-[12.5px] tabular-nums"
          />
        </div>

        <div className="flex flex-col gap-1.5">
          <Label htmlFor={`member-${index}-health`} className="text-[12px] font-medium text-fg-2">
            Health check
          </Label>
          <Select value={member.health} onValueChange={(health) => onChange({ health })}>
            <SelectTrigger id={`member-${index}-health`} className="h-8 w-full bg-bg text-[12.5px]">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {healths.map((health) => (
                <SelectItem key={health} value={health}>
                  {health}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>

        <div className="flex flex-col gap-1.5">
          <Label htmlFor={`member-${index}-health-path`} className="text-[12px] font-medium text-fg-2">
            Health path
          </Label>
          <Input
            id={`member-${index}-health-path`}
            value={member.health_path}
            placeholder="/"
            onChange={(event) => onChange({ health_path: event.target.value })}
            className="h-8 bg-bg font-mono text-[12.5px]"
          />
        </div>
      </div>
    </div>
  );
}
