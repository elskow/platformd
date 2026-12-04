export const ROLES = ["viewer", "operator", "owner"] as const;

export type UserFilter = "all" | "active" | "disabled";
