import type { VolumeForm } from "@/api/client";
import { pickFreeManagedPort } from "@/lib/app-rules";

let nextMemberId = 1;

export function allocateMemberId(): string {
  const id = `m-${nextMemberId}`;
  nextMemberId += 1;
  return id;
}

export interface MemberForm {
  _id?: string;
  name: string;
  kind: string;
  health: string;
  links: string;
  deployment: string;
  profile: string;
  image: string;
  port: string;
  target_port: string;
  command: string;
  mem: string;
  cpu: string;
  idle_timeout: string;
  cold_start_budget: string;
  health_path: string;
  env_file: boolean;
  volumes: VolumeForm[];
  backup_hour: string;
  backup_keep: string;
  env_text: string;
  expose_route: boolean;
  route_host: string;
}

export type MemberPatch = Partial<MemberForm>;

export function blankForm(blank: Record<string, string>, usedPorts: Iterable<number>): MemberForm {
  return {
    _id: allocateMemberId(),
    name: "",
    kind: blank.kind ?? "web",
    health: blank.health ?? "http",
    links: blank.links ?? "",
    deployment: blank.deployment ?? "",
    profile: blank.profile ?? "go",
    image: blank.image ?? "",
    port: pickFreeManagedPort(usedPorts),
    target_port: "",
    command: "",
    mem: blank.mem ?? "64MiB",
    cpu: blank.cpu ?? "0.25",
    idle_timeout: blank.idle_timeout ?? "10m",
    cold_start_budget: blank.cold_start_budget ?? "15s",
    health_path: blank.health_path ?? "/healthz",
    env_file: false,
    volumes: [],
    backup_hour: "",
    backup_keep: "",
    env_text: "",
    expose_route: true,
    route_host: "",
  };
}
