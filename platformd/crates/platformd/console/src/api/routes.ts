import { request } from "./client";

export interface RouteRow {
  name: string;
  host: string;
  url: string;
  configured: boolean;
}

export function routes(): Promise<{ routes: RouteRow[] }> {
  return request<{ routes: RouteRow[] }>("/api/routes");
}

export async function setRoute(name: string, host?: string): Promise<void> {
  await request<unknown>(`/api/routes/${encodeURIComponent(name)}`, {
    method: "PUT",
    body: JSON.stringify(host === undefined ? {} : { host }),
  });
}

export async function deleteRoute(name: string): Promise<void> {
  await request<unknown>(`/api/routes/${encodeURIComponent(name)}`, {
    method: "DELETE",
  });
}
