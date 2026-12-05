import type { VolumeForm } from "@/api/client";

export const NAME_RE = /^[a-z][a-z0-9-]{1,30}[a-z0-9]$/;
export const PINNED_IMAGE_RE = /@sha256:[0-9a-f]{64}$/i;

export const KIND_DESCRIPTIONS: Record<string, string> = {
  web: "Public HTTPS route, wakes on request and sleeps when idle",
  service: "Internal background service (DB, cache), no public route",
  job: "Scheduled or one-off worker, no traffic or health probe",
};

export function allowedHealthsForKind(kind: string): string[] {
  if (kind === "service") return ["tcp", "none"];
  if (kind === "job") return ["none"];
  return ["http"];
}

export function isPinnedImage(image: string): boolean {
  return PINNED_IMAGE_RE.test(image.trim());
}

export function parseMemMib(raw: string): number | null {
  const match = raw.trim().match(/^(\d+)\s*(MiB|GiB)$/);
  if (!match) return null;
  const value = Number(match[1]);
  if (!Number.isFinite(value) || value <= 0) return null;
  return match[2] === "GiB" ? value * 1024 : value;
}

export function parseDurationSecs(raw: string): number | null {
  const match = raw.trim().match(/^(\d+)(s|m|h)$/);
  if (!match) return null;
  const value = Number(match[1]);
  if (!Number.isFinite(value)) return null;
  if (match[2] === "s") return value;
  if (match[2] === "m") return value * 60;
  return value * 3600;
}

export function pickFreeManagedPort(usedPorts: Iterable<number>): string {
  const used = new Set(usedPorts);
  for (let port = 8100; port <= 8199; port++) {
    if (!used.has(port)) return String(port);
  }
  return "8100";
}

export function pickFreeNativePort(usedPorts: Iterable<number>, kind: string): string {
  const used = new Set(usedPorts);
  const candidates = kind === "job" ? [9000, 9001, 9002, 9010] : [5432, 6379, 8080, 3000, 9000];
  for (const port of candidates) {
    if (!used.has(port) && (port < 8100 || port > 8199)) return String(port);
  }
  for (let port = 9000; port <= 9999; port++) {
    if (!used.has(port)) return String(port);
  }
  return "5432";
}

export interface ValidatableAppFields {
  name: string;
  kind: string;
  health: string;
  port: string;
  image: string;
  profile: string;
  mem: string;
  cpu: string;
  idle_timeout: string;
  cold_start_budget: string;
  health_path: string;
  volumes: VolumeForm[];
  backup_hour: string;
  backup_keep: string;
}

export function validateAppFields(
  fields: ValidatableAppFields,
  profiles: { name: string; floor_mib: number }[],
): Record<string, string> {
  const errors: Record<string, string> = {};
  const name = fields.name.trim();
  if (!name) {
    errors.name = "App name is required.";
  } else if (!NAME_RE.test(name)) {
    errors.name = "Use 3–32 lowercase letters, numbers, or hyphens; start with a letter and end with a letter or number.";
  }

  if (!fields.image.trim()) {
    errors.image = "Container image is required.";
  } else if (/\s/.test(fields.image.trim())) {
    errors.image = "Image reference cannot contain spaces.";
  }

  const port = Number(fields.port.trim());
  if (!Number.isInteger(port) || port < 1 || port > 65535) {
    errors.port = "Port must be an integer between 1 and 65535.";
  } else if (fields.kind === "web" && (port < 8100 || port > 8199)) {
    errors.port = "Web apps use a managed port in 8100–8199.";
  } else if (fields.kind !== "web" && port >= 8100 && port <= 8199) {
    errors.port = "Services and jobs declare their own real port outside 8100–8199 (e.g. 5432 or 6379).";
  }

  if (!allowedHealthsForKind(fields.kind).includes(fields.health)) {
    errors.health =
      fields.kind === "web"
        ? "Web apps must use http health check."
        : fields.kind === "service"
          ? "Services use tcp or none health check."
          : "Jobs use none for health check.";
  }

  if (fields.health === "http" && !fields.health_path.trim().startsWith("/")) {
    errors.health_path = "Health path must start with / (e.g. /healthz).";
  }

  const memMib = parseMemMib(fields.mem);
  const floor = profiles.find((p) => p.name === fields.profile)?.floor_mib;
  if (memMib === null) {
    errors.mem = "Memory must look like 64MiB, 256MiB, or 1GiB.";
  } else if (floor !== undefined && memMib < floor) {
    errors.mem = `Memory is below the ${floor}MiB minimum for ${fields.profile}.`;
  }

  if (fields.cpu.trim()) {
    const cpu = Number(fields.cpu.trim());
    if (!Number.isFinite(cpu) || cpu <= 0 || cpu > 4) {
      errors.cpu = "CPU must be > 0 and <= 4.";
    }
  }

  if (fields.idle_timeout.trim()) {
    const idle = parseDurationSecs(fields.idle_timeout);
    if (idle === null || idle < 60 || idle > 86400) {
      errors.idle_timeout = "Idle timeout must be 60s–24h (e.g. 10m, 600s).";
    }
  }

  if (fields.cold_start_budget.trim()) {
    const cold = parseDurationSecs(fields.cold_start_budget);
    if (cold === null || cold < 5 || cold > 50) {
      errors.cold_start_budget = "Cold start budget must be 5s–50s (e.g. 15s).";
    }
  }

  for (const volume of fields.volumes) {
    if (!volume.name.trim() && !volume.path.trim()) continue;
    if (!volume.name.trim()) {
      errors.volumes = "Every volume needs a name.";
      break;
    }
    if (!volume.path.trim().startsWith("/")) {
      errors.volumes = "Volume mount path must start with /.";
      break;
    }
    if (volume.path.trim() === "/run" || volume.path.trim().startsWith("/run/")) {
      errors.volumes = "Volume path cannot live under /run.";
      break;
    }
  }

  const hasHour = fields.backup_hour.trim() !== "";
  const hasKeep = fields.backup_keep.trim() !== "";
  if (hasHour || hasKeep) {
    const hour = Number(fields.backup_hour.trim());
    const keep = Number(fields.backup_keep.trim());
    if (!hasHour || !Number.isInteger(hour) || hour < 0 || hour > 23) {
      errors.backup_hour = "Backup hour must be 0–23 (UTC).";
    }
    if (!hasKeep || !Number.isInteger(keep) || keep < 1) {
      errors.backup_keep = "Retention count must be at least 1.";
    }
  }

  return errors;
}
