import type { AppForm } from "@/api/client";

export const MEMORY_PRESETS = [
  { label: "64MiB", mib: 64 },
  { label: "128MiB", mib: 128 },
  { label: "256MiB", mib: 256 },
  { label: "512MiB", mib: 512 },
  { label: "1GiB", mib: 1024 },
];

export const CPU_PRESETS = ["0.1", "0.25", "0.5", "1.0", "2.0"];

export function buildAppYamlLines(name: string, form: AppForm): string[] {
  const lines: string[] = [`- name: ${name}`, `  image: ${form.image || '""'}`, `  port: ${form.port}`];

  if (form.deployment.trim()) {
    lines.push(`  deployment: ${form.deployment.trim()}`);
  }
  lines.push(`  profile: ${form.profile}`, `  mem: ${form.mem}`, `  cpu: ${form.cpu}`);

  if (form.health) {
    lines.push(`  health: ${form.health}`);
  }
  if (form.health === "http" && form.health_path) {
    lines.push(`  health_path: ${form.health_path}`);
  }
  if (form.idle_timeout) {
    lines.push(`  idle_timeout: ${form.idle_timeout}`);
  }
  if (form.cold_start_budget) {
    lines.push(`  cold_start_budget: ${form.cold_start_budget}`);
  }
  if (form.backup_hour !== "" || form.backup_keep !== "") {
    lines.push("  backup:");
    if (form.backup_hour !== "") lines.push(`    hour: ${form.backup_hour}`);
    if (form.backup_keep !== "") lines.push(`    keep: ${form.backup_keep}`);
  }
  if (form.volumes.length > 0) {
    lines.push("  volumes:");
    for (const vol of form.volumes) {
      lines.push(`    - name: ${vol.name || '""'}`, `      path: ${vol.path || '""'}`);
    }
  }
  if (form.links.length > 0) {
    lines.push("  links:");
    for (const link of form.links) {
      lines.push(`    - ${link}`);
    }
  }
  if (form.env_file) {
    lines.push("  env_file: true");
  }

  return lines;
}

export type YamlPreviewLine = { line: string; changed: boolean };

export function buildYamlDiffPreview(
  name: string,
  current: AppForm,
  original: AppForm | null,
  dirty: boolean,
): YamlPreviewLine[] {
  const nextLines = buildAppYamlLines(name, current);
  const prevSet = new Set(original ? buildAppYamlLines(name, original) : nextLines);
  return nextLines.map((line) => ({
    line,
    changed: dirty && !prevSet.has(line),
  }));
}
