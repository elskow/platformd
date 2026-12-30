import { request, type BuildStatus, type Kind } from "./client";

export type ProjectState = "pending" | "ready" | "stale" | "error";

export interface ProjectQuota {
  mib: number;
  apps: number;
}

export interface ProjectApp {
  name: string;
  kind: Kind;
  image: string;
  port: number;
}

export interface ProjectStatus {
  state: ProjectState;
  commit: string | null;
  evaluated_at: number | null;
  last_error: string | null;
}

export interface ProjectRow {
  name: string;
  repo: string;
  branch: string;
  path: string;
  quota: ProjectQuota;
  status: ProjectStatus;
  build: BuildStatus | null;
  apps: ProjectApp[];
  routed: { name: string; host: string }[];
}

export interface ProjectsView {
  projects: ProjectRow[];
  limits: { budget_mib: number; max_apps: number };
  default_quota?: ProjectQuota;
  local_headroom: ProjectQuota;
}

export interface ProjectSource {
  name: string;
  repo: string;
  branch: string;
  path: string;
}

export interface ProjectPreviewApp {
  name: string;
  kind: Kind;
  image: string | null;
  port: number;
}

export interface ProjectPreview {
  apps: ProjectPreviewApp[];
  errors: string[];
}

export function projects(): Promise<ProjectsView> {
  return request<ProjectsView>("/api/projects");
}

export function project(name: string): Promise<ProjectRow> {
  return request<ProjectRow>(`/api/projects/${encodeURIComponent(name)}`);
}

export function previewProject(source: ProjectSource): Promise<ProjectPreview> {
  return request<ProjectPreview>("/api/projects/preview", {
    method: "POST",
    body: JSON.stringify(source),
  });
}

export function createProject(
  source: ProjectSource & { quota_mib?: number; quota_apps?: number },
): Promise<{ created: string }> {
  return request<{ created: string }>("/api/projects", {
    method: "POST",
    body: JSON.stringify(source),
  });
}

export function syncProject(name: string): Promise<{ accepted: boolean }> {
  return request<{ accepted: boolean }>(
    `/api/projects/${encodeURIComponent(name)}/sync`,
    { method: "POST", body: "{}" },
  );
}

export async function deleteProject(name: string): Promise<void> {
  await request<unknown>(`/api/projects/${encodeURIComponent(name)}`, {
    method: "DELETE",
    body: JSON.stringify({ confirm: name }),
  });
}

