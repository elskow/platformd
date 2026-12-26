import { useMutation, useQueryClient } from "@tanstack/react-query";

import { api, setCsrfToken, type AppForm, type ConsoleView } from "./client";
import { keys } from "./query-keys";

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

export function useSaveEnv() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ name, content }: { name: string; content: string }) =>
      api.saveEnv(name, content),
    onSuccess: (_, { name }) =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: keys.env(name) }),
        queryClient.invalidateQueries({ queryKey: keys.app(name) }),
        queryClient.invalidateQueries({ queryKey: keys.apps }),
        queryClient.invalidateQueries({ queryKey: keys.dashboard }),
        queryClient.invalidateQueries({ queryKey: keys.audit }),
      ]),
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
        queryClient.invalidateQueries({ queryKey: keys.deployForm }),
        queryClient.invalidateQueries({ queryKey: keys.spec }),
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
        queryClient.invalidateQueries({ queryKey: keys.deployForm }),
        queryClient.invalidateQueries({ queryKey: keys.spec }),
        queryClient.invalidateQueries({ queryKey: keys.audit }),
      ]),
  });
}

export function useBackupNow() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (name: string) => api.backupNow(name),
    onSuccess: () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: keys.backups }),
        queryClient.invalidateQueries({ queryKey: keys.audit }),
      ]),
  });
}

export function useSaveAppForm(name: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (form: AppForm) => api.saveAppForm(name, form),
    onSuccess: () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: keys.appForm(name) }),
        queryClient.invalidateQueries({ queryKey: keys.apps }),
        queryClient.invalidateQueries({ queryKey: keys.app(name) }),
        queryClient.invalidateQueries({ queryKey: keys.deployForm }),
        queryClient.invalidateQueries({ queryKey: keys.spec }),
        queryClient.invalidateQueries({ queryKey: keys.audit }),
      ]),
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
        queryClient.invalidateQueries({ queryKey: keys.deployForm }),
        queryClient.invalidateQueries({ queryKey: keys.spec }),
        queryClient.invalidateQueries({ queryKey: keys.audit }),
      ]),
  });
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

export function useAddRegistry() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({
      host,
      username,
      password,
      verify = false,
    }: {
      host: string;
      username: string;
      password: string;
      verify?: boolean;
    }) => api.addRegistry(host, username, password, verify),
    onSettled: () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: keys.registries }),
        queryClient.invalidateQueries({ queryKey: keys.audit }),
      ]),
  });
}

export function useRemoveRegistry() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ host }: { host: string }) => api.removeRegistry(host),
    onSettled: () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: keys.registries }),
        queryClient.invalidateQueries({ queryKey: keys.audit }),
      ]),
  });
}

export function useGroupApps() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ deployment, apps }: { deployment: string; apps: string[] }) =>
      api.group(deployment, apps),
    onSuccess: (result) =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: keys.apps }),
        queryClient.invalidateQueries({ queryKey: keys.deployForm }),
        queryClient.invalidateQueries({ queryKey: keys.spec }),
      ]).then(() => result),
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
      const targetLifecycle = action === "start" ? "running" : "stopped";
      queryClient.setQueryData<ConsoleView>(keys.apps, {
        ...previous,
        deployments: previous.deployments.map((card) =>
          card.name === name
            ? {
                ...card,
                state: targetLifecycle,
                running: action === "start" ? card.total : 0,
                healthy: action === "start" ? card.total : 0,
                members: card.members.map((m) => ({ ...m, lifecycle: targetLifecycle })),
              }
            : card,
        ),
      });
      return { previous };
    },
    onError: (_error, _variables, context) => {
      if (context?.previous) queryClient.setQueryData(keys.apps, context.previous);
    },
    onSettled: () =>
      Promise.all([
        queryClient.invalidateQueries({ queryKey: keys.apps }),
        queryClient.invalidateQueries({ queryKey: keys.dashboard }),
        queryClient.invalidateQueries({ queryKey: keys.audit }),
      ]),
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
        queryClient.invalidateQueries({ queryKey: keys.audit }),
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
