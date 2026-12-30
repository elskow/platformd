import { request } from "./client";

export interface GithubSettings {
  configured: boolean;
  app_id: number | null;
  slug: string | null;
  installation_id: number | null;
  install_url: string | null;
  has_webhook_secret?: boolean;
  webhook_url?: string | null;
}

export interface GithubStatus {
  configured: boolean;
  has_installation: boolean;
  installation_id: number | null;
  install_url: string | null;
  has_webhook_secret?: boolean;
  webhook_url?: string | null;
}

export interface GithubInstallation {
  id: number;
  account: string;
}

export interface GithubRepo {
  full_name: string;
  default_branch: string;
}

export function githubSettings(): Promise<GithubSettings> {
  return request<GithubSettings>("/api/github/settings");
}

export function githubStatus(): Promise<GithubStatus> {
  return request<GithubStatus>("/api/github/status");
}

export function saveGithubSettings(fields: {
  app_id: number;
  slug: string;
  private_key?: string;
  webhook_secret?: string;
}): Promise<{ saved: boolean; has_webhook_secret?: boolean; webhook_url?: string | null }> {
  return request<{ saved: boolean; has_webhook_secret?: boolean; webhook_url?: string | null }>(
    "/api/github/settings",
    {
      method: "PUT",
      body: JSON.stringify(fields),
    },
  );
}

export function githubInstallations(): Promise<{ installations: GithubInstallation[] }> {
  return request<{ installations: GithubInstallation[] }>("/api/github/installations");
}

export function attachInstallation(installationId: number): Promise<{ saved: boolean }> {
  return request<{ saved: boolean }>("/api/github/installation", {
    method: "PUT",
    body: JSON.stringify({ installation_id: installationId }),
  });
}

export function githubRepos(installationId: number): Promise<{ repos: GithubRepo[] }> {
  return request<{ repos: GithubRepo[] }>(
    `/api/github/repos?installation_id=${encodeURIComponent(String(installationId))}`,
  );
}

export function githubBranches(
  installationId: number,
  repo: string,
): Promise<{ branches: string[] }> {
  return request<{ branches: string[] }>(
    `/api/github/branches?installation_id=${encodeURIComponent(String(installationId))}&repo=${encodeURIComponent(repo)}`,
  );
}
