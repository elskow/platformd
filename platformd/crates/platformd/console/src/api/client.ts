export type Kind = "web" | "service" | "job";

export type Lifecycle =
  | "running"
  | "asleep"
  | "waking"
  | "failed"
  | "stopped"
  | "unconfigured";

export type DeploymentState = "running" | "asleep" | "partial" | "stopped";

export interface AppRow {
  name: string;
  kind: Kind;
  lifecycle: Lifecycle;
  port: number;
  url?: string;
  deployment?: string;
  origin: "local" | "project";
  project?: string;
  detail: string;
  remedy: string;
  pending: boolean;
}

export interface DeploymentCard {
  name: string;
  state: DeploymentState;
  running: number;
  healthy: number;
  total: number;
  members: AppRow[];
}

export interface ConsoleView {
  deployments: DeploymentCard[];
  ungrouped: AppRow[];
}

export interface Chart {
  path: string;
  area: string;
  min_label: string;
  max_label: string;
  has_data: boolean;
}

export interface Summary {
  running: number;
  asleep: number;
  failed: number;
  unconfigured: number;
  total: number;
  memory_used: string;
  memory_total: string;
  memory_percent: string;
  memory_bar_percent: number;
  load_one: string;
  load_five: string;
  load_fifteen: string;
  load_percent: number;
  requests_window: string;
  window_minutes: string;
  active_connections: string;
  uptime: string;
  samples: string;
  has_history: boolean;
  has_nginx: boolean;
  memory_chart: Chart;
  requests_chart: Chart;
}

export interface WorkloadRow {
  name: string;
  lifecycle: Lifecycle;
  remedy: string;
  detail: string;
  deployment?: string;
}

export interface DashboardData {
  summary: Summary;
  attention: WorkloadRow[];
  attention_total: number;
  unmanaged: string[];
}

export interface VolumeForm {
  name: string;
  path: string;
}

export interface AppForm {
  name: string;
  kind: string;
  health: string;
  links: string;
  deployment: string;
  profile: string;
  image: string;
  port: string;
  mem: string;
  cpu: string;
  idle_timeout: string;
  cold_start_budget: string;
  health_path: string;
  env_file: boolean;
  volumes: VolumeForm[];
  backup_hour: string;
  backup_keep: string;
}

export interface BackupRow {
  workload: string;
  hour: number;
  keep: number;
  volumes: string[];
  last_run: number | null;
  archives: number;
}

export interface PaletteRow {
  label: string;
  hint: string;
  url: string;
}

export interface EnvFile {
  content: string;
}

export interface SpecDocument {
  path: string;
  yaml: string;
}

export interface ExistingAppInfo {
  name: string;
  deployment: string | null;
}

export interface DeployForm {
  blank: Record<string, string>;
  profiles: { name: string; label: string; floor_mib: number }[];
  kinds: string[];
  healths: string[];
  max_members: number;
  used_ports: number[];
  existing_apps: ExistingAppInfo[];
  existing_deployments: string[];
}

export interface UserRow {
  username: string;
  role: "viewer" | "operator" | "owner";
  created_at: number;
  disabled: boolean;
}

export interface UsersData {
  users: UserRow[];
  roles: string[];
}

export interface AuditRow {
  at: number;
  actor: string;
  action: string;
  failed: boolean;
  subject?: string | null;
  detail?: string | null;
}

export interface RegistriesData {
  hosts: string[];
}

export interface AppDetail {
  name: string;
  kind: Kind;
  lifecycle: Lifecycle;
  detail: string;
  remedy: string;
  port: number;
  url?: string | null;
  deployment?: string | null;
  origin: "local" | "project";
  project?: string;
  required_env?: string[];
  missing_env?: string[];
  image: string;
  has_backup: boolean;
  backup_label: string;
  has_lastgood: boolean;
  logs_visible: boolean;
  logs: { timestamp: string; message: string }[];
}

export interface Session {
  user: string;
  role: "viewer" | "operator" | "owner";
  csrf: string;
  can_operate: boolean;
  can_administer: boolean;
}

export class ApiError extends Error {
  constructor(
    readonly status: number,
    message: string,
    readonly fields: Record<string, string> = {},
  ) {
    super(message);
    this.name = "ApiError";
  }
}

interface ErrorBody {
  error?: string;
  fields?: Record<string, string>;
}

let csrfToken: string | null = null;

export function setCsrfToken(token: string | null): void {
  csrfToken = token;
}

export async function request<T>(
  path: string,
  init: RequestInit & { method?: string } = {},
): Promise<T> {
  const headers = new Headers(init.headers);
  const method = init.method ?? "GET";
  if (method !== "GET") {
    headers.set("X-CSRF-Token", csrfToken ?? "");
    if (init.body && !headers.has("Content-Type")) {
      headers.set("Content-Type", "application/json");
    }
  }

  const response = await fetch(path, {
    ...init,
    method,
    headers,
    credentials: "same-origin",
  });

  if (response.redirected || response.status === 303) {
    throw new ApiError(401, "sign in required");
  }

  const raw = await response.text();
  const body: unknown = raw ? JSON.parse(raw) : null;

  if (!response.ok) {
    const failure = (body ?? {}) as ErrorBody;
    throw new ApiError(
      response.status,
      failure.error ?? response.statusText,
      failure.fields ?? {},
    );
  }
  return body as T;
}

export const api = {
  session: () => request<Session>("/api/session"),
  logout: () => request<{ redirect: string }>("/api/auth/logout", { method: "POST" }),
  apps: () => request<ConsoleView>("/api/apps"),
  dashboard: () => request<DashboardData>("/api/dashboard"),
  users: () => request<UsersData>("/api/users"),
  deployForm: () => request<DeployForm>("/api/deployments/new"),
  palette: (query: string) =>
    request<{ rows: PaletteRow[] }>(`/api/palette?q=${encodeURIComponent(query)}`),
  env: (name: string) => request<EnvFile>(`/api/apps/${encodeURIComponent(name)}/env`),
  spec: () => request<SpecDocument>("/api/spec"),
  saveSpec: (yaml: string) =>
    request<{ saved: boolean }>("/api/spec", {
      method: "PUT",
      body: JSON.stringify({ yaml }),
    }),
  backups: () => request<{ rows: BackupRow[] }>("/api/backups"),
  backupNow: (name: string) =>
    request<{ notice: string }>(`/api/apps/${encodeURIComponent(name)}/backup`, {
      method: "POST",
      body: "{}",
    }),
  appForm: (name: string) =>
    request<{
      form: AppForm;
      project?: string;
      existing_apps: ExistingAppInfo[];
      existing_deployments: string[];
    }>(`/api/apps/${encodeURIComponent(name)}/form`),
  saveAppForm: (name: string, form: AppForm) =>
    request<{ saved: string }>(`/api/apps/${encodeURIComponent(name)}`, {
      method: "PUT",
      body: JSON.stringify({ form }),
    }),
  resolveImage: (image: string) =>
    request<{ pinned: string }>("/api/images/resolve", {
      method: "POST",
      body: JSON.stringify({ image }),
    }),
  reconcile: () =>
    request<{
      generation: number;
      apps_seen: number;
      transitioned: number;
      routes_applied: boolean;
      routes_error: string | null;
    }>("/api/reconcile", {
      method: "POST",
      body: "{}",
    }),
  restoreApp: (name: string) =>
    request<{ restored: boolean; name: string; notice: string }>(
      `/api/apps/${encodeURIComponent(name)}/restore`,
      { method: "POST", body: "{}" },
    ),
  saveEnv: (name: string, content: string) =>
    request<{ saved: boolean }>(`/api/apps/${encodeURIComponent(name)}/env`, {
      method: "PUT",
      body: JSON.stringify({ content }),
    }),
  deleteApp: (name: string) =>
    request<{ deleted: string }>(`/api/apps/${encodeURIComponent(name)}`, {
      method: "DELETE",
      body: JSON.stringify({ confirm: name }),
    }),
  deleteDeployment: (name: string) =>
    request<{ deleted: string; apps: number }>(`/api/deployments/${encodeURIComponent(name)}`, {
      method: "DELETE",
      body: JSON.stringify({ confirm: name }),
    }),
  createDeployment: (
    deployment: string,
    members: { form: AppForm; env_text: string }[],
  ) =>
    request<{ deployment: string; apps: number }>("/api/deployments", {
      method: "POST",
      body: JSON.stringify({ deployment, members }),
    }),
  createUser: (username: string, password: string) =>
    request<{ username: string }>("/api/users", {
      method: "POST",
      body: JSON.stringify({ username, password }),
    }),
  userAction: (
    name: string,
    action: "role" | "toggle" | "password",
    payload: { role?: string; password?: string },
  ) =>
    request<{ username: string }>(`/api/users/${encodeURIComponent(name)}/${action}`, {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  registries: () => request<RegistriesData>("/api/registries"),
  addRegistry: (host: string, username: string, password: string, verify: boolean) =>
    request<{ host: string }>("/api/registries", {
      method: "POST",
      body: JSON.stringify({ host, username, password, verify }),
    }),
  removeRegistry: (host: string) =>
    request<{ host: string }>("/api/registries/remove", {
      method: "POST",
      body: JSON.stringify({ host }),
    }),
  audit: () => request<{ entries: AuditRow[] }>("/api/audit"),
  app: (name: string) =>
    request<AppDetail>(`/api/apps/${encodeURIComponent(name)}`),
  group: (deployment: string, apps: string[]) =>
    request<{ deployment: string; moved: number }>("/api/apps/group", {
      method: "POST",
      body: JSON.stringify({ deployment, apps }),
    }),
  deploymentAction: (name: string, action: "start" | "stop") =>
    request<{ deployment: string; action: string }>(
      `/api/deployments/${encodeURIComponent(name)}/${action}`,
      { method: "POST" },
    ),
  retry: (name: string) =>
    request<{ retried: boolean; name: string }>(
      `/api/workloads/${encodeURIComponent(name)}/retry`,
      { method: "POST" },
    ),
};
