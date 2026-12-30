import type { VolumeForm } from "@/api/client";

export const NAME_RE = /^[a-z][a-z0-9-]{1,30}[a-z0-9]$/;
export const PINNED_IMAGE_RE = /@sha256:[0-9a-f]{64}$/i;
export const MIN_MEM_MIB = 32;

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

export function defaultHealthForKind(kind: string, port: string): string {
  if (kind === "web") return "http";
  if (kind === "service") return port.trim() ? "tcp" : "none";
  return "none";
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

export interface ValidatableAppFields {
  name: string;
  kind: string;
  health: string;
  port: string;
  image: string;
  mem: string;
  cpu: string;
  idle_timeout: string;
  cold_start_budget: string;
  health_path: string;
  volumes: VolumeForm[];
  backup_hour: string;
  backup_keep: string;
}

export function validateAppFields(fields: ValidatableAppFields): Record<string, string> {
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

  const portText = fields.port.trim();
  if (fields.kind === "job") {
    if (portText) {
      errors.port = "Jobs cannot declare a port.";
    }
  } else if (portText) {
    const port = Number(portText);
    if (!Number.isInteger(port) || port < 1 || port > 65535) {
      errors.port = "Port must be an integer between 1 and 65535.";
    }
  } else if (fields.kind === "service" && fields.health === "tcp") {
    errors.port = "TCP health checks require a container port.";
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
  if (memMib === null) {
    errors.mem = "Memory must look like 64MiB, 128MiB, or 1GiB.";
  } else if (memMib < MIN_MEM_MIB) {
    errors.mem = `Memory must be at least ${MIN_MEM_MIB}MiB.`;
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
