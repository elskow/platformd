import { useMemo, useState } from "react";
import { CheckCircle2, Search, Shield, UserPlus, UserX, Users, X } from "lucide-react";

import { useSession, useUsers } from "../api/hooks";
import { ApiError } from "../api/client";
import { AddUserCard } from "@/components/users/AddUserCard";
import { UserListRow } from "@/components/users/UserListRow";
import { UsersSkeleton } from "@/components/users/UsersSkeleton";
import type { UserFilter } from "@/components/users/filters";
import { ROW_GRID_ADMIN, ROW_GRID_READONLY } from "@/components/users/row-grid";
import { PageActions, PageHead, PageSub, RetryEmpty } from "@/components/page";
import { Button } from "@/components/ui/button";

export function UsersPage() {
  const session = useSession();
  const users = useUsers();
  const canAct = session.data?.role === "owner";
  const me = session.data?.user;

  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<UserFilter>("all");
  const [adding, setAdding] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);

  const allUsers = users.data?.users ?? [];

  const stats = useMemo(() => {
    const disabled = allUsers.filter((user) => user.disabled).length;
    const active = allUsers.length - disabled;
    const owners = allUsers.filter((user) => user.role === "owner").length;
    const operators = allUsers.filter((user) => user.role === "operator").length;
    const viewers = allUsers.length - owners - operators;
    return {
      total: allUsers.length,
      active,
      disabled,
      owners,
      operators,
      viewers,
    };
  }, [allUsers]);

  const filteredUsers = useMemo(() => {
    const needle = query.trim().toLowerCase();
    return allUsers.filter((user) => {
      if (filter === "active" && user.disabled) return false;
      if (filter === "disabled" && !user.disabled) return false;
      if (!needle) return true;
      return user.username.toLowerCase().includes(needle) || user.role.toLowerCase().includes(needle);
    });
  }, [allUsers, query, filter]);

  const isFiltering = query.trim() !== "" || filter !== "all";
  const rowGrid = canAct ? ROW_GRID_ADMIN : ROW_GRID_READONLY;

  const filters: { id: UserFilter; label: string; count: number }[] = [
    { id: "all", label: "All", count: stats.total },
    { id: "active", label: "Active", count: stats.active },
    { id: "disabled", label: "Disabled", count: stats.disabled },
  ];

  const cell =
    "flex min-w-0 flex-col justify-between bg-bg p-4 transition-colors duration-[120ms] ease-quiet hover:bg-surface-2/40";
  const labelRow = "flex items-center justify-between gap-2 text-[11.5px] font-medium text-muted";
  const value = "mt-2 text-[22px] font-semibold leading-none tracking-[-0.03em] tabular-nums text-fg";
  const meta = "mt-1.5 truncate text-[11.5px] text-muted";

  return (
    <div className="flex flex-col gap-6">
      <PageHead>
        <div>
          <h1>Users</h1>
          <PageSub>Manage console access, roles, and account credentials.</PageSub>
        </div>
        {canAct ? (
          <PageActions>
            <Button
              type="button"
              variant={adding ? "ghost" : "primary"}
              className={adding ? "border border-border" : undefined}
              onClick={() => setAdding((open) => !open)}
            >
              {adding ? <X aria-hidden="true" /> : <UserPlus aria-hidden="true" />}
              {adding ? "Close" : "Add user"}
            </Button>
          </PageActions>
        ) : null}
      </PageHead>

      {notice ? (
        <div
          className="flex items-center justify-between gap-3 rounded-lg border border-border bg-bg px-3.5 py-2.5 text-[12.5px] text-fg-2"
          role="status"
        >
          <div className="flex items-center gap-2">
            <CheckCircle2 className="size-4 shrink-0 text-green" aria-hidden="true" />
            <span>{notice}</span>
          </div>
          <Button
            type="button"
            variant="ghost"
            size="icon"
            className="size-6 text-muted hover:text-fg"
            aria-label="Dismiss notification"
            onClick={() => setNotice(null)}
          >
            <X className="size-3.5" aria-hidden="true" />
          </Button>
        </div>
      ) : null}

      {adding && canAct ? (
        <AddUserCard
          onCreated={(username) => {
            setAdding(false);
            setNotice(`Created user ${username} as viewer.`);
          }}
          onCancel={() => setAdding(false)}
        />
      ) : null}

      {users.isPending ? (
        <UsersSkeleton />
      ) : users.isError ? (
        <RetryEmpty
          message={users.error instanceof ApiError ? users.error.message : "Could not load users."}
          onRetry={() => void users.refetch()}
        />
      ) : (
        <>
          <div className="grid grid-cols-3 gap-px overflow-hidden rounded-lg border border-border bg-border [@media(max-width:820px)]:grid-cols-1">
            <div className={cell}>
              <div>
                <div className={labelRow}>
                  <span>Total users</span>
                  <Users className="size-3.5 text-faint" aria-hidden="true" />
                </div>
                <div className={value}>{stats.total}</div>
              </div>
              <div className={meta}>
                {stats.active} active
                {stats.disabled > 0 ? ` · ${stats.disabled} disabled` : ""}
              </div>
            </div>

            <div className={cell}>
              <div>
                <div className={labelRow}>
                  <span>Roles</span>
                  <Shield className="size-3.5 text-faint" aria-hidden="true" />
                </div>
                <div className={value}>{stats.owners + stats.operators}</div>
              </div>
              <div className={meta}>
                {stats.owners} owner · {stats.operators} operator · {stats.viewers} viewer
              </div>
            </div>

            <div className={cell}>
              <div>
                <div className={labelRow}>
                  <span>Disabled</span>
                  <UserX className={`size-3.5 ${stats.disabled > 0 ? "text-red" : "text-faint"}`} aria-hidden="true" />
                </div>
                <div className={`${value} ${stats.disabled > 0 ? "text-red" : ""}`}>{stats.disabled}</div>
              </div>
              <div className={meta}>{stats.disabled > 0 ? "Blocked from signing in" : "All accounts can sign in"}</div>
            </div>
          </div>

          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="relative min-w-55 flex-1">
              <Search
                className="pointer-events-none absolute left-3 top-1/2 size-3.5 -translate-y-1/2 text-faint"
                aria-hidden="true"
              />
              <input
                type="search"
                value={query}
                onChange={(event) => setQuery(event.target.value)}
                placeholder="Filter by username or role..."
                aria-label="Filter by username or role"
                className="h-8 w-full rounded-control border border-border bg-bg pl-8 pr-8 text-[12.5px] text-fg placeholder:text-faint transition-colors duration-120 ease-quiet focus:border-fg-2/40 focus:outline-none"
              />
              {query ? (
                <button
                  type="button"
                  onClick={() => setQuery("")}
                  aria-label="Clear filter"
                  className="absolute right-2 top-1/2 grid size-5 -translate-y-1/2 place-items-center rounded text-faint hover:text-fg"
                >
                  <X className="size-3.5" aria-hidden="true" />
                </button>
              ) : null}
            </div>

            <div
              role="group"
              aria-label="Filter by status"
              className="inline-flex items-center rounded-control border border-border bg-bg p-0.5"
            >
              {filters.map((item) => {
                const active = filter === item.id;
                return (
                  <button
                    key={item.id}
                    type="button"
                    onClick={() => setFilter(item.id)}
                    className={`inline-flex h-7 items-center gap-1.5 rounded-[calc(var(--radius-control)-2px)] px-2.5 text-[12px] font-medium transition-colors duration-120 ease-quiet ${
                      active ? "bg-surface-2 text-fg" : "text-muted hover:text-fg"
                    }`}
                  >
                    <span>{item.label}</span>
                    <span className="font-mono text-[10.5px] tabular-nums text-faint">{item.count}</span>
                  </button>
                );
              })}
            </div>
          </div>

          {filteredUsers.length === 0 ? (
            <div className="flex flex-col items-center justify-center rounded-lg border border-dashed border-border bg-bg px-6 py-12 text-center">
              <p className="m-0 text-[13px] font-medium text-fg">No matching users</p>
              <p className="m-0 mt-1 text-[12px] text-muted">Try adjusting your search query or status filter.</p>
              {isFiltering ? (
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  className="mt-3 border border-border"
                  onClick={() => {
                    setQuery("");
                    setFilter("all");
                  }}
                >
                  Clear filters
                </Button>
              ) : null}
            </div>
          ) : (
            <section className="overflow-hidden rounded-lg border border-border bg-bg">
              <div className="flex items-center justify-between gap-2 border-b border-border bg-surface-2/40 px-4 py-2.5">
                <div className="flex items-center gap-2">
                  <h2 className="m-0 text-[13px] font-medium tracking-[-0.01em] text-fg">Accounts</h2>
                  <span className="inline-flex h-4.5 min-w-4.5 items-center justify-center rounded-full border border-border bg-bg px-1.5 font-mono text-[10.5px] tabular-nums text-muted">
                    {filteredUsers.length}
                  </span>
                </div>
                <span className="font-mono text-[11px] text-faint">
                  {isFiltering ? `Showing ${filteredUsers.length} of ${stats.total}` : "Console access"}
                </span>
              </div>

              <div
                aria-hidden="true"
                className={`${rowGrid} border-b border-border bg-surface-2/20 px-4 py-1.5 text-[11px] font-medium text-faint ${
                  canAct ? "[@media(max-width:1024px)]:hidden" : "[@media(max-width:820px)]:hidden"
                }`}
              >
                <span>User</span>
                <span>Status</span>
                <span>Role</span>
                {canAct ? <span className="text-right">Actions</span> : null}
              </div>

              <ul className="m-0 list-none divide-y divide-border p-0">
                {filteredUsers.map((user) => (
                  <UserListRow
                    key={user.username}
                    user={user}
                    isSelf={user.username === me}
                    canAct={canAct}
                    onNotice={setNotice}
                  />
                ))}
              </ul>
            </section>
          )}
        </>
      )}
    </div>
  );
}
