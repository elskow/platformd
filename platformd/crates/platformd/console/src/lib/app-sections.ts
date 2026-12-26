import type { AppForm } from "@/api/client";

export type SectionDirty = {
  runtime: boolean;
  health: boolean;
  storage: boolean;
  deps: boolean;
  count: number;
};

export function sectionDirty(current: AppForm | null, original: AppForm | null): SectionDirty {
  if (!current || !original) {
    return { runtime: false, health: false, storage: false, deps: false, count: 0 };
  }

  const runtime =
    current.image !== original.image ||
    current.deployment !== original.deployment ||
    current.profile !== original.profile ||
    (current.target_port ?? "") !== (original.target_port ?? "") ||
    (current.command ?? "") !== (original.command ?? "") ||
    current.mem !== original.mem ||
    current.cpu !== original.cpu;

  const health =
    current.health !== original.health ||
    current.health_path !== original.health_path ||
    current.idle_timeout !== original.idle_timeout ||
    current.cold_start_budget !== original.cold_start_budget;

  const storage =
    current.backup_hour !== original.backup_hour ||
    current.backup_keep !== original.backup_keep ||
    JSON.stringify(current.volumes) !== JSON.stringify(original.volumes);

  const deps =
    current.env_file !== original.env_file || JSON.stringify(current.links) !== JSON.stringify(original.links);

  const count = [runtime, health, storage, deps].filter(Boolean).length;

  return { runtime, health, storage, deps, count };
}
