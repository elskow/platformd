export type Kind = "web" | "service" | "job";

export type Lifecycle =
  | "running"
  | "frozen"
  | "asleep"
  | "waking"
  | "failed"
  | "stopped"
  | "unconfigured";

export type DeploymentState = "running" | "frozen" | "asleep" | "partial" | "stopped" | "failed" | "waking";

export type BuildState = "idle" | "building" | "succeeded" | "failed";

export interface BuildStatus {
  id: string;
  state: BuildState;
  commit?: string | null;
  started_at: number;
  finished_at: number;
  error?: string | null;
}


export interface AppRow {
  name: string;
  kind: Kind;
  lifecycle: Lifecycle;
  port: number | null;
  mem_limit_mib?: number;
  memory_mib?: number | null;
  oom_kills?: number | null;
  url?: string;
  routed?: boolean;
  route_host?: string | null;
  deployment?: string;
  origin: "local" | "project";
  project?: string;
  detail: string;
  remedy: string;
  pending: boolean;
  always_on?: boolean;
}

export interface ComponentOverrides {
  mem?: string | null;
  cpu?: number | null;
  idle_timeout?: string | null;
  cold_start_budget?: string | null;
  always_on?: boolean | null;
}

export interface ProjectSummary {
  repo: string;
  branch: string;
  path: string;
  state: "pending" | "ready" | "stale" | "error";
  commit?: string | null;
  evaluated_at?: number | null;
  last_error?: string | null;
  quota_mib: number;
  quota_apps: number;
  components?: Record<string, ComponentOverrides>;
  build: BuildStatus | null;
}

export interface DeploymentCard {
  name: string;
  state: DeploymentState;
  running: number;
  healthy: number;
  total: number;
  project?: ProjectSummary;
  members: AppRow[];
}

export interface ConsoleView {
  deployments: DeploymentCard[];
  ungrouped: AppRow[];
  limits?: {
    budget_mib: number;
    max_apps: number;
    enforce_limits?: boolean;
    scale_to_zero?: boolean;
  };
  local_headroom?: { mib: number; apps: number };
}

export interface ChartPoint {
  at: number;
  value: number;
  detail?: string;
}

export interface Chart {
  has_data: boolean;
  points: ChartPoint[];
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
  swap_used?: string | null;
  swap_total?: string | null;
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

export interface ProjectIssue {
  name: string;
  repo: string;
  branch: string;
  state: "stale" | "error";
  last_error?: string | null;
}

export interface DashboardData {
  summary: Summary;
  attention: WorkloadRow[];
  attention_total: number;
  project_issues?: ProjectIssue[];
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
  image: string;
  port: string;
  command?: string;
  mem: string;
  cpu: string;
  idle_timeout: string;
  cold_start_budget: string;
  always_on?: boolean;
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
  kinds: string[];
  healths: string[];
  max_members: number;
  dns_suffix?: string;
  enforce_limits?: boolean;
  scale_to_zero?: boolean;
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
  port: number | null;
  mem_limit_mib?: number;
  memory_mib?: number | null;
  oom_kills?: number | null;
  url?: string | null;
  routed?: boolean;
  route_host?: string | null;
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

export interface ImportNotice {
  service?: string;
  message: string;
}

export interface ImportedMember {
  name: string;
  kind: string;
  health: string;
  links: string;
  image: string;
  port: string;
  command: string;
  mem: string;
  cpu: string;
  idle_timeout: string;
  cold_start_budget: string;
  always_on?: boolean;
  health_path: string;
  volumes: VolumeForm[];
  env_text: string;
  expose_route: boolean;
  route_host: string;
}

export interface ComposeImportResult {
  deployment_suggestion?: string | null;
  members: ImportedMember[];
  warnings: ImportNotice[];
  errors: ImportNotice[];
}
