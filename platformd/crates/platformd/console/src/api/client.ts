import type {
  AppDetail,
  AppForm,
  AuditRow,
  BackupRow,
  ComposeImportResult,
  ConsoleView,
  DashboardData,
  DeployForm,
  EnvFile,
  ExistingAppInfo,
  PaletteRow,
  RegistriesData,
  Session,
  SpecDocument,
  UsersData,
} from "./types";

export * from "./types";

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

let redirectingToLogin = false;

export function redirectToLogin(): void {
  if (redirectingToLogin || typeof window === "undefined") return;
  redirectingToLogin = true;
  const target = `${window.location.pathname}${window.location.search}${window.location.hash}`;
  window.location.assign(`/auth/login?next=${encodeURIComponent(target)}`);
}

let csrfToken: string | null = null;

export function setCsrfToken(token: string | null): void {
  csrfToken = token;
}

export function getCsrfToken(): string {
  return csrfToken ?? "";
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
  let body: unknown = null;
  if (raw) {
    try {
      body = JSON.parse(raw);
    } catch {
      if (!response.ok) {
        throw new ApiError(response.status, response.statusText || `HTTP ${response.status}`);
      }
      throw new ApiError(response.status, "Server returned an unexpected non-JSON response.");
    }
  }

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
  session: async () => {
    const session = await request<Session>("/api/session");
    setCsrfToken(session.csrf);
    return session;
  },
  logout: () => request<{ redirect: string }>("/api/auth/logout", { method: "POST" }),
  apps: () => request<ConsoleView>("/api/apps"),
  dashboard: () => request<DashboardData>("/api/dashboard"),
  users: () => request<UsersData>("/api/users"),
  deployForm: () => request<DeployForm>("/api/deployments/new"),
  importCompose: (yaml: string, deployment = "") =>
    request<ComposeImportResult>("/api/deployments/import-compose", {
      method: "POST",
      body: JSON.stringify({ yaml, deployment }),
    }),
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
      enforce_limits?: boolean;
      scale_to_zero?: boolean;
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
    request<{ saved: boolean; restarted?: boolean }>(`/api/apps/${encodeURIComponent(name)}/env`, {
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
    routes: { name: string; host?: string; disabled?: boolean }[] = [],
  ) =>
    request<{ deployment: string; apps: number }>("/api/deployments", {
      method: "POST",
      body: JSON.stringify({ deployment, members, routes }),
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
  app: (name: string, lines?: number) =>
    request<AppDetail>(
      `/api/apps/${encodeURIComponent(name)}${lines ? `?lines=${lines}` : ""}`,
    ),
  group: (deployment: string, apps: string[]) =>
    request<{ deployment: string; moved: number }>("/api/apps/group", {
      method: "POST",
      body: JSON.stringify({ deployment, apps }),
    }),
  deploymentAction: (name: string, action: "start" | "stop" | "restart") =>
    request<{ deployment: string; action: string }>(
      `/api/deployments/${encodeURIComponent(name)}/${action}`,
      { method: "POST" },
    ),
  restartWorkload: (name: string) =>
    request<{ restarted: boolean; name: string }>(
      `/api/workloads/${encodeURIComponent(name)}/restart`,
      { method: "POST" },
    ),
  retry: (name: string) =>
    request<{ retried: boolean; name: string }>(
      `/api/workloads/${encodeURIComponent(name)}/retry`,
      { method: "POST" },
    ),
};
