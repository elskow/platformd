import { useMutation, useQuery, useQueryClient, type QueryClient } from "@tanstack/react-query";

import { keys } from "./hooks";
import type { ComponentOverrides } from "./client";
import {
  attachInstallation,
  githubBranches,
  githubInstallations,
  githubRepos,
  githubSettings,
  githubStatus,
  saveGithubSettings,
} from "./github";
import {
  createProject,
  deleteProject,
  previewProject,
  project,
  projects,
  syncProject,
  updateProject,
  type ProjectRow,
  type ProjectSource,
  type ProjectUpdateBody,
} from "./projects";
import { deleteRoute, routes, setRoute } from "./routes";

const projectKeys = {
  projects: ["projects"] as const,
  project: (name: string) => ["projects", name] as const,
  routes: ["routes"] as const,
  githubSettings: ["github", "settings"] as const,
  githubStatus: ["github", "status"] as const,
  githubInstallations: ["github", "installations"] as const,
  githubRepos: (installation: number) => ["github", "repos", installation] as const,
  githubBranches: (installation: number, repo: string) =>
    ["github", "branches", installation, repo] as const,
};

function invalidateProjects(queryClient: QueryClient) {
  return Promise.all([
    queryClient.invalidateQueries({ queryKey: projectKeys.projects }),
    queryClient.invalidateQueries({ queryKey: keys.apps }),
    queryClient.invalidateQueries({ queryKey: keys.dashboard }),
    queryClient.invalidateQueries({ queryKey: keys.audit }),
  ]);
}

function invalidateRoutes(queryClient: QueryClient) {
  return Promise.all([
    queryClient.invalidateQueries({ queryKey: projectKeys.routes }),
    invalidateProjects(queryClient),
  ]);
}

function invalidateGithub(queryClient: QueryClient) {
  return Promise.all([
    queryClient.invalidateQueries({ queryKey: projectKeys.githubSettings }),
    queryClient.invalidateQueries({ queryKey: projectKeys.githubStatus }),
    queryClient.invalidateQueries({ queryKey: projectKeys.githubInstallations }),
    queryClient.invalidateQueries({ queryKey: keys.audit }),
  ]);
}

function rowIsBuilding(row: ProjectRow): boolean {
  return row.build?.state === "building";
}

export function useProjects() {
  return useQuery({
    queryKey: projectKeys.projects,
    queryFn: projects,
    retry: false,
    refetchInterval: (query) => {
      const data = query.state.data;
      if (!data) return 30_000;
      return data.projects.some(rowIsBuilding) ? 5_000 : 30_000;
    },
  });
}

export function useProject(name: string) {
  return useQuery({
    queryKey: projectKeys.project(name),
    queryFn: () => project(name),
    retry: false,
    refetchInterval: (query) => {
      const data = query.state.data;
      if (!data) return 30_000;
      return rowIsBuilding(data) ? 5_000 : 30_000;
    },
  });
}

export function useRoutes() {
  return useQuery({ queryKey: projectKeys.routes, queryFn: routes, retry: false });
}

export function useGithubSettings(enabled = true) {
  return useQuery({
    queryKey: projectKeys.githubSettings,
    queryFn: githubSettings,
    enabled,
    staleTime: 60_000,
    retry: false,
  });
}

export function useGithubStatus(enabled = true) {
  return useQuery({
    queryKey: projectKeys.githubStatus,
    queryFn: githubStatus,
    enabled,
    staleTime: 30_000,
    retry: false,
  });
}

export function useGithubInstallations(enabled = true) {
  return useQuery({
    queryKey: projectKeys.githubInstallations,
    queryFn: githubInstallations,
    enabled,
    retry: false,
  });
}

export function useGithubRepos(installationId: number | null) {
  return useQuery({
    queryKey: projectKeys.githubRepos(installationId ?? 0),
    queryFn: () => githubRepos(installationId ?? 0),
    enabled: installationId !== null,
    retry: false,
  });
}

export function useGithubBranches(installationId: number | null, repo: string) {
  return useQuery({
    queryKey: projectKeys.githubBranches(installationId ?? 0, repo),
    queryFn: () => githubBranches(installationId ?? 0, repo),
    enabled: installationId !== null && repo !== "",
    retry: false,
  });
}

export function usePreviewProject() {
  return useMutation({ mutationFn: (source: ProjectSource) => previewProject(source) });
}

export function useCreateProject() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (
      source: ProjectSource & {
        quota_mib?: number;
        quota_apps?: number;
        components?: Record<string, ComponentOverrides>;
      },
    ) => createProject(source),
    onSuccess: () => invalidateProjects(queryClient),
  });
}

export function useUpdateProject(name: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (body: ProjectUpdateBody) => updateProject(name, body),
    onSuccess: () => invalidateProjects(queryClient),
  });
}

export function useSyncProject() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (name: string) => syncProject(name),
    onSuccess: () => invalidateProjects(queryClient),
  });
}

export function useDeleteProject() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (name: string) => deleteProject(name),
    onSuccess: () => invalidateProjects(queryClient),
  });
}


export function useSetRoute() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ name, host }: { name: string; host?: string }) => setRoute(name, host),
    onSuccess: () => invalidateRoutes(queryClient),
  });
}

export function useDeleteRoute() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (name: string) => deleteRoute(name),
    onSuccess: () => invalidateRoutes(queryClient),
  });
}

export function useSaveGithubSettings() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (fields: {
      app_id: number;
      slug: string;
      private_key?: string;
      webhook_secret?: string;
    }) => saveGithubSettings(fields),
    onSuccess: () => invalidateGithub(queryClient),
  });
}

export function useAttachInstallation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (installationId: number) => attachInstallation(installationId),
    onSuccess: () => invalidateGithub(queryClient),
  });
}
