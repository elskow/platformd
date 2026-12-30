import { useEffect } from "react";
import { keepPreviousData, useQuery, useQueryClient } from "@tanstack/react-query";

import { api, type ConsoleView, type Session } from "./client";
import { keys } from "./query-keys";

export { keys };
export {
  useAddRegistry,
  useBackupNow,
  useCreateDeployment,
  useCreateUser,
  useDeleteApp,
  useDeleteDeployment,
  useDeploymentAction,
  useGroupApps,
  useImportCompose,
  useLogout,
  useReconcile,
  useRemoveRegistry,
  useResolveImage,
  useRestartWorkload,
  useRestoreApp,
  useRetry,
  useSaveAppForm,
  useSaveEnv,
  useSaveSpec,
  useUserAction,
} from "./mutation-hooks";
export type { ConsoleView, Session };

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
    let timer: ReturnType<typeof setTimeout> | null = null;
    const onState = () => {
      if (timer !== null) return;
      timer = setTimeout(() => {
        timer = null;
        void queryClient.invalidateQueries({ queryKey: keys.apps, exact: true });
        void queryClient.invalidateQueries({ queryKey: keys.dashboard });
        void queryClient.invalidateQueries({ queryKey: keys.settings });
      }, 250);
    };
    source.addEventListener("state", onState);
    return () => {
      if (timer !== null) clearTimeout(timer);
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
        data.deployments.some(
          (d) =>
            d.project?.build?.state === "building" ||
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

export function usePalette(query: string, enabled = true) {
  return useQuery({
    queryKey: keys.palette(query),
    queryFn: () => api.palette(query),
    placeholderData: (previous) => previous,
    staleTime: 30_000,
    retry: false,
    enabled,
  });
}

export function useSpec() {
  return useQuery({ queryKey: keys.spec, queryFn: api.spec, retry: false });
}

export function useEnv(name: string) {
  return useQuery({
    queryKey: keys.env(name),
    queryFn: () => api.env(name),
    retry: false,
  });
}

export function useBackups() {
  return useQuery({ queryKey: keys.backups, queryFn: api.backups, retry: false });
}

export function useAppForm(name: string) {
  return useQuery({
    queryKey: keys.appForm(name),
    queryFn: () => api.appForm(name),
    retry: false,
  });
}

export function useDeployForm(enabled = true) {
  return useQuery({
    queryKey: keys.deployForm,
    queryFn: api.deployForm,
    staleTime: 5 * 60_000,
    retry: false,
    enabled,
  });
}

export function useUsers() {
  return useQuery({ queryKey: keys.users, queryFn: api.users, retry: false });
}

export function useRegistries() {
  return useQuery({ queryKey: keys.registries, queryFn: api.registries, retry: false });
}

export function useAudit(enabled = true) {
  return useQuery({ queryKey: keys.audit, queryFn: api.audit, retry: false, enabled });
}

export function useApp(name: string, live = true, lines?: number) {
  return useQuery({
    queryKey: lines ? ([...keys.app(name), lines] as const) : keys.app(name),
    queryFn: () => api.app(name, lines),
    placeholderData: keepPreviousData,
    refetchInterval: live ? 30_000 : false,
  });
}
