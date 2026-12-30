import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";

import { request } from "./client";
import { keys } from "./query-keys";

export interface DnsSettings {
  suffix: string;
}

export interface ApiSettings {
  public_url: string | null;
  allow_registration: boolean;
  session_ttl_secs: number | null;
}

export interface FleetSettings {
  max_apps: number;
  budget_mib: number;
  default_quota_mib: number;
  default_quota_apps: number;
  warm_after_secs: number;
}

export interface ProjectsSettings {
  poll_interval_secs: number;
  nix_timeout_secs: number;
  build_timeout_secs: number;
  max_build_log_bytes: number;
  build_max_jobs: number;
  build_cores: number;
  build_mem_mib: number;
  build_cpu_percent: number;
  allow_ifd: boolean;
}

export interface RetentionSettings {
  images: boolean;
  data: boolean;
  nix: boolean;
  nix_gc_interval_secs: number;
  nix_gc_max_mib: number;
}

export interface RuntimeSettings {
  dns: DnsSettings;
  api: ApiSettings;
  fleet: FleetSettings;
  projects: ProjectsSettings;
  retention: RetentionSettings;
}

export interface HostConfigSummary {
  config_path: string;
  config_writable: boolean;
  api_bind: string;
  spec_path: string;
  manage_systemd: boolean;
  secure_cookies: boolean;
  nix_bin: string;
  podman_bin: string;
  max_connections: number;
  max_contract_bytes: number;
}

export interface NixGcRecord {
  ran_at: number;
  status: string;
  detail?: string | null;
  cache_files_removed: number;
}

export interface NixGcStatus {
  running: boolean;
  queued: boolean;
  last: NixGcRecord | null;
}

export interface FleetUsage {
  apps: number;
  budget_mib_used: number;
  projects: number;
}

export interface SettingsResponse {
  settings: RuntimeSettings;
  host: HostConfigSummary;
  nix_gc: NixGcStatus;
  usage: FleetUsage;
}

export interface SaveSettingsResponse extends SettingsResponse {
  reconcile_triggered: boolean;
}

export function fetchSettings(): Promise<SettingsResponse> {
  return request<SettingsResponse>("/api/settings");
}

export function saveSettings(settings: RuntimeSettings): Promise<SaveSettingsResponse> {
  return request<SaveSettingsResponse>("/api/settings", {
    method: "PUT",
    body: JSON.stringify(settings),
  });
}

export function triggerNixGc(): Promise<{ queued: boolean; nix_gc: NixGcStatus }> {
  return request<{ queued: boolean; nix_gc: NixGcStatus }>("/api/settings/nix-gc", {
    method: "POST",
  });
}

export function useSettings() {
  return useQuery({
    queryKey: keys.settings,
    queryFn: fetchSettings,
    refetchInterval: (query) => {
      const gc = query.state.data?.nix_gc;
      return gc && (gc.running || gc.queued) ? 3_000 : false;
    },
  });
}

export function useSaveSettings() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: saveSettings,
    onSuccess: (data) => {
      queryClient.setQueryData(keys.settings, data);
      void queryClient.invalidateQueries({ queryKey: keys.apps });
      void queryClient.invalidateQueries({ queryKey: keys.dashboard });
      void queryClient.invalidateQueries({ queryKey: ["projects"] });
      void queryClient.invalidateQueries({ queryKey: ["github"] });
      void queryClient.invalidateQueries({ queryKey: keys.audit });
    },
  });
}

export function useTriggerNixGc() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: triggerNixGc,
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: keys.settings });
      void queryClient.invalidateQueries({ queryKey: keys.audit });
    },
  });
}
