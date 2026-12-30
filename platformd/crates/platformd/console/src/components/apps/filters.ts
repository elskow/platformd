import type { AppRow } from "@/api/client";

export type FilterState = "all" | "running" | "attention";

export function isAttention(lifecycle: string) {
  return lifecycle === "failed" || lifecycle === "unconfigured";
}

export function matchesApp(app: AppRow, query: string, filter: FilterState) {
  if (filter === "running" && app.lifecycle !== "running") return false;
  if (filter === "attention" && !isAttention(app.lifecycle)) return false;
  if (!query) return true;
  const hay = `${app.name} ${app.kind} ${app.port ?? ""} ${app.url ?? ""} ${app.detail ?? ""}`.toLowerCase();
  return hay.includes(query);
}
