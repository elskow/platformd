
import type { AppForm } from "@/api/client";

export const MEMORY_PRESETS = [
  { label: "64MiB", mib: 64 },
  { label: "128MiB", mib: 128 },
  { label: "256MiB", mib: 256 },
  { label: "512MiB", mib: 512 },
  { label: "1GiB", mib: 1024 },
];

export const CPU_PRESETS = ["0.1", "0.25", "0.5", "1.0", "2.0"];

/**
 * Normalize links before generating YAML.
 *
 * A string must be treated as one link, not iterated character by character.
 * Arrays are cleaned and empty entries are discarded.
 */
function normalizeLinks(value: unknown): string[] {
  if (typeof value === "string") {
    return value
      .split(",")
      .map((link) => link.trim())
      .filter(Boolean);
  }

  if (!Array.isArray(value)) {
    return [];
  }

  return value
    .filter((link): link is string => typeof link === "string")
    .map((link) => link.trim())
    .filter(Boolean);
}

/**
 * Quote YAML string values safely.
 * JSON string quoting is compatible with YAML double-quoted scalars.
 */
function yamlString(value: string): string {
  return JSON.stringify(value);
}

export function buildAppYamlLines(
  name: string,
  form: AppForm,
): string[] {
  const lines: string[] = [
    `- name: ${yamlString(name)}`,
    `  image: ${form.image ? yamlString(form.image) : '""'}`,
    `  port: ${form.port}`,
  ];

  if (form.kind && form.kind !== "web") {
    lines.push(`  kind: ${yamlString(form.kind)}`);
  }

  if (form.target_port?.trim()) {
    lines.push(`  target_port: ${form.target_port.trim()}`);
  }

  if (form.command?.trim()) {
    lines.push(`  command: ${yamlString(form.command.trim())}`);
  }

  if (form.deployment.trim()) {
    lines.push(`  deployment: ${yamlString(form.deployment.trim())}`);
  }

  lines.push(
    `  profile: ${yamlString(form.profile)}`,
    `  mem: ${yamlString(form.mem)}`,
    `  cpu: ${yamlString(form.cpu)}`,
  );

  if (form.health) {
    lines.push(`  health: ${yamlString(form.health)}`);
  }

  if (form.health === "http" && form.health_path) {
    lines.push(`  health_path: ${yamlString(form.health_path)}`);
  }

  if (form.idle_timeout) {
    lines.push(`  idle_timeout: ${form.idle_timeout}`);
  }

  if (form.cold_start_budget) {
    lines.push(`  cold_start_budget: ${form.cold_start_budget}`);
  }

  if (form.backup_hour !== "" || form.backup_keep !== "") {
    lines.push("  backup:");

    if (form.backup_hour !== "") {
      lines.push(`    hour: ${form.backup_hour}`);
    }

    if (form.backup_keep !== "") {
      lines.push(`    keep: ${form.backup_keep}`);
    }
  }

  if (form.volumes.length > 0) {
    lines.push("  volumes:");

    for (const volume of form.volumes) {
      lines.push(
        `    - name: ${volume.name ? yamlString(volume.name) : '""'}`,
        `      path: ${volume.path ? yamlString(volume.path) : '""'}`,
      );
    }
  }

  const links = normalizeLinks(form.links);

  if (links.length > 0) {
    lines.push("  links:");

    for (const link of links) {
      lines.push(`    - ${yamlString(link)}`);
    }
  }

  if (form.env_file) {
    lines.push("  env_file: true");
  }

  return lines;
}

export type YamlPreviewLine = {
  line: string;
  changed: boolean;
};

export function buildYamlDiffPreview(
  name: string,
  current: AppForm,
  original: AppForm | null,
  dirty: boolean,
): YamlPreviewLine[] {
  const nextLines = buildAppYamlLines(name, current);

  const previousLines = original
    ? buildAppYamlLines(name, original)
    : nextLines;

  const previousSet = new Set(previousLines);

  return nextLines.map((line) => ({
    line,
    changed: dirty && !previousSet.has(line),
  }));
}
