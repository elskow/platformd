import { useEffect } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";

import { api, setCsrfToken, type AppForm, type ConsoleView, type Session } from "./client";

export const keys = {
  session: ["session"] as const,
  dashboard: ["dashboard"] as const,
  users: ["users"] as const,
  deployForm: ["deploy-form"] as const,
  palette: (query: string) => ["palette", query] as const,
  env: (name: string) => ["env", name] as const,
  spec: ["spec"] as const,
  appForm: (name: string) => ["app-form", name] as const,
  backups: ["backups"] as const,
  registries: ["registries"] as const,
  audit: ["audit"] as const,
  apps: ["apps"] as const,
  app: (name: string) => ["apps", name] as const,
};

export function useSession() {
  return useQuery({
    queryKey: keys.session,
    queryFn: api.session,
    staleTime: 60_000,
    retry: false,
  });
}

export function useEventStream(enabled = true) {
  const queryClient = useQueryClient();
  useEffect(() => {
    if (!enabled || typeof EventSource === "undefined") return;
    const source = new EventSource("/api/events");
    const onState = () => {
      void queryClient.invalidateQueries({ queryKey: keys.apps });
      void queryClient.invalidateQueries({ queryKey: keys.dashboard });
    };
    source.addEventListener("state", onState);
    return () => {
      source.removeEventListener("state", onState);
      source.close();
    };
  }, [enabled, queryClient]);
}

export function useApps() {
  return useQuery({
    queryKey: keys.apps,
    queryFn: api.apps,
    refetchInterval: (query) => {
      const data = query.state.data;
      if (!data) return 30_000;
      const busy =
        data.deployments.some((d) =>
          d.members.some((m) => m.pending || m.lifecycle === "waking"),
        ) || data.ungrouped.some((m) => m.pending || m.lifecycle === "waking");
      return busy ? 5_000 : 30_000;
    },
  });
}

export function useDashboard() {
  return useQuery({
    queryKey: keys.dashboard,
    queryFn: api.dashboard,
    refetchInterval: (query) => {
      const data = query.state.data;
      const busy = data?.attention.some((row) => row.lifecycle === "waking") ?? false;
      return busy ? 5_000 : 30_000;
    },
  });
}

export function usePalette(query: string) {
  return useQuery({
    queryKey: keys.palette(query),
    queryFn: () => api.palette(query),
    placeholderData: (previous) => previous,
    staleTime: 30_000,
    retry: false,
  });
}

export function useSpec() {
  return useQuery({ queryKey: keys.spec, queryFn: api.spec, retry: false });
}

export function useSaveSpec() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (yaml: string) => api.saveSpec(yaml),
    onSuccess: () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: keys.spec }),
        queryClient.invalidateQueries({ queryKey: keys.apps }),
        queryClient.invalidateQueries({ queryKey: keys.dashboard }),
        queryClient.invalidateQueries({ queryKey: keys.audit }),
      ]),
  });
}

export function useEnv(name: string) {
  return useQuery({
    queryKey: keys.env(name),
    queryFn: () => api.env(name),
    retry: false,
  });
}

export function useSaveEnv() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ name, content }: { name: string; content: string }) =>
      api.saveEnv(name, content),
    onSuccess: (_, { name }) => {
      void queryClient.invalidateQueries({ queryKey: keys.env(name) });
      void queryClient.invalidateQueries({ queryKey: keys.app(name) });
      return queryClient.invalidateQueries({ queryKey: keys.apps });
    },
  });
}

export function useDeleteApp() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (name: string) => api.deleteApp(name),
    onSuccess: () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: keys.apps }),
        queryClient.invalidateQueries({ queryKey: keys.dashboard }),
        queryClient.invalidateQueries({ queryKey: keys.audit }),
      ]),
  });
}

export function useDeleteDeployment() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (name: string) => api.deleteDeployment(name),
    onSuccess: () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: keys.apps }),
        queryClient.invalidateQueries({ queryKey: keys.dashboard }),
        queryClient.invalidateQueries({ queryKey: keys.audit }),
      ]),
  });
}

export function useBackups() {
  return useQuery({ queryKey: keys.backups, queryFn: api.backups, retry: false });
}

export function useBackupNow() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (name: string) => api.backupNow(name),
    onSuccess: () => Promise.all([
      queryClient.invalidateQueries({ queryKey: keys.backups }),
      queryClient.invalidateQueries({ queryKey: keys.audit }),
    ]),
  });
}

export function useAppForm(name: string) {
  return useQuery({
    queryKey: keys.appForm(name),
    queryFn: () => api.appForm(name),
    retry: false,
  });
}

export function useSaveAppForm(name: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (form: AppForm) => api.saveAppForm(name, form),
    onSuccess: () => Promise.all([
      queryClient.invalidateQueries({ queryKey: keys.appForm(name) }),
      queryClient.invalidateQueries({ queryKey: keys.apps }),
      queryClient.invalidateQueries({ queryKey: keys.app(name) }),
      queryClient.invalidateQueries({ queryKey: keys.audit }),
    ]),
  });
}

export function useDeployForm() {
  return useQuery({
    queryKey: keys.deployForm,
    queryFn: api.deployForm,
    staleTime: 5 * 60_000,
    retry: false,
  });
}

export function useImportCompose() {
  return useMutation({
    mutationFn: ({ yaml, deployment }: { yaml: string; deployment?: string }) =>
      api.importCompose(yaml, deployment),
  });
}

export function useCreateDeployment() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({
      deployment,
      members,
      routes = [],
    }: {
      deployment: string;
      members: { form: AppForm; env_text: string }[];
      routes?: { name: string; host?: string }[];
    }) => api.createDeployment(deployment, members, routes),
    onSuccess: () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: keys.apps }),
        queryClient.invalidateQueries({ queryKey: keys.dashboard }),
        queryClient.invalidateQueries({ queryKey: keys.audit }),
      ]),
  });
}

export function useUsers() {
  return useQuery({ queryKey: keys.users, queryFn: api.users, retry: false });
}

export function useCreateUser() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ username, password }: { username: string; password: string }) =>
      api.createUser(username, password),
    onSettled: () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: keys.users }),
        queryClient.invalidateQueries({ queryKey: keys.audit }),
      ]),
  });
}

export function useUserAction() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({
      name,
      action,
      role,
      password,
    }: {
      name: string;
      action: "role" | "toggle" | "password";
      role?: string;
      password?: string;
    }) => api.userAction(name, action, { role, password }),
    onSettled: () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: keys.users }),
        queryClient.invalidateQueries({ queryKey: keys.audit }),
      ]),
  });
}

export function useRegistries() {
  return useQuery({ queryKey: keys.registries, queryFn: api.registries, retry: false });
}

export function useRegistryChange() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ host, username, password, verify }: {
      host: string;
      username?: string;
      password?: string;
      verify?: boolean;
    }) =>
      username && password
        ? api.addRegistry(host, username, password, verify ?? false)
        : api.removeRegistry(host),
    onSettled: () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: keys.registries }),
        queryClient.invalidateQueries({ queryKey: keys.audit }),
      ]),
  });
}

export function useAudit(enabled = true) {
  return useQuery({ queryKey: keys.audit, queryFn: api.audit, retry: false, enabled });
}

export function useApp(name: string, live = true, lines?: number) {
  return useQuery({
    queryKey: lines ? ([...keys.app(name), lines] as const) : keys.app(name),
    queryFn: () => api.app(name, lines),
    refetchInterval: live ? 30_000 : false,
  });
}

export function useGroupApps() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ deployment, apps }: { deployment: string; apps: string[] }) =>
      api.group(deployment, apps),
    onSuccess: (result) =>
      queryClient.invalidateQueries({ queryKey: keys.apps }).then(() => result),
  });
}

export function useDeploymentAction() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ name, action }: { name: string; action: "start" | "stop" | "restart" }) =>
      api.deploymentAction(name, action),
    onMutate: async ({ name, action }): Promise<{ previous?: ConsoleView }> => {
      if (action === "restart") return { previous: undefined };
      await queryClient.cancelQueries({ queryKey: keys.apps });
      const previous = queryClient.getQueryData<ConsoleView>(keys.apps);
      if (!previous) return { previous };
      queryClient.setQueryData<ConsoleView>(keys.apps, {
        ...previous,
        deployments: previous.deployments.map((card) =>
          card.name === name
            ? {
                ...card,
                state: action === "start" ? "running" : "stopped",
                running: action === "start" ? card.total : 0,
                healthy: action === "start" ? card.total : 0,
              }
            : card,
        ),
      });
      return { previous };
    },
    onError: (_error, _variables, context) => {
      if (context?.previous) queryClient.setQueryData(keys.apps, context.previous);
    },
    onSettled: () => queryClient.invalidateQueries({ queryKey: keys.apps }),
  });
}

export function useRestartWorkload() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (name: string) => api.restartWorkload(name),
    onSettled: (_data, _error, name) =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: keys.apps }),
        queryClient.invalidateQueries({ queryKey: keys.app(name) }),
        queryClient.invalidateQueries({ queryKey: keys.dashboard }),
      ]),
  });
}

export function useRetry() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (name: string) => api.retry(name),
    onSettled: (_data, _error, name) =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: keys.apps }),
        queryClient.invalidateQueries({ queryKey: keys.app(name) }),
        queryClient.invalidateQueries({ queryKey: keys.dashboard }),
      ]),
  });
}

export function useResolveImage() {
  return useMutation({
    mutationFn: (image: string) => api.resolveImage(image),
  });
}

export function useReconcile() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: () => api.reconcile(),
    onSettled: () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: keys.apps }),
        queryClient.invalidateQueries({ queryKey: keys.dashboard }),
        queryClient.invalidateQueries({ queryKey: keys.spec }),
      ]),
  });
}

export function useRestoreApp() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (name: string) => api.restoreApp(name),
    onSettled: (_data, _error, name) =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: keys.apps }),
        queryClient.invalidateQueries({ queryKey: keys.app(name) }),
        queryClient.invalidateQueries({ queryKey: keys.dashboard }),
        queryClient.invalidateQueries({ queryKey: keys.audit }),
      ]),
  });
}

export type { ConsoleView, Session };

/** Sign out: revoke the session server-side, drop the cached session, leave. */
export function useLogout() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: api.logout,
    onSuccess: ({ redirect }) => {
      setCsrfToken(null);
      queryClient.clear();
      window.location.assign(redirect);
    },
  });
}
