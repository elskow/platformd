import { useEffect, useMemo, useState } from "react";
import {
  Check,
  CheckCircle2,
  KeyRound,
  LoaderCircle,
  Search,
  Shield,
  UserCheck,
  UserPlus,
  Users,
  UserX,
  X,
} from "lucide-react";

import { useSession, useUsers, useUserAction, useCreateUser } from "../api/hooks";
import { ApiError } from "../api/client";
import type { UserRow } from "../api/client";
import { StatusDot } from "@/components/status-dot";
import { PageActions, PageHead, PageSub, RetryEmpty } from "@/components/page";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";

const ROLES = ["viewer", "operator", "owner"] as const;

type UserFilter = "all" | "active" | "disabled";

const ROW_GRID_ADMIN =
  "grid grid-cols-[minmax(0,1fr)_5.5rem_12rem_13.5rem] items-center gap-x-4 gap-y-2.5 [@media(max-width:1024px)]:flex [@media(max-width:1024px)]:flex-col [@media(max-width:1024px)]:items-stretch";

const ROW_GRID_READONLY =
  "grid grid-cols-[minmax(0,1fr)_5.5rem_8rem] items-center gap-x-4 gap-y-2.5 [@media(max-width:820px)]:flex [@media(max-width:820px)]:flex-col [@media(max-width:820px)]:items-stretch";

function UsersSkeleton() {
  return (
    <div className="flex flex-col gap-6" aria-busy="true" aria-label="Loading users">
      <div className="grid grid-cols-3 gap-px overflow-hidden rounded-lg border border-border bg-border [@media(max-width:820px)]:grid-cols-1">
        {[0, 1, 2].map((index) => (
          <div key={index} className="bg-bg p-4">
            <div className="h-3 w-24 animate-pulse rounded bg-surface-2" />
            <div className="mt-3 h-6 w-14 animate-pulse rounded bg-surface-2" />
            <div className="mt-2 h-3 w-32 animate-pulse rounded bg-surface-2" />
          </div>
        ))}
      </div>

      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="h-8 min-w-55 flex-1 animate-pulse rounded-control bg-surface-2" />
        <div className="h-8 w-52 animate-pulse rounded-control bg-surface-2" />
      </div>

      <div className="overflow-hidden rounded-lg border border-border bg-bg">
        <div className="border-b border-border bg-surface-2/40 px-4 py-3">
          <div className="h-3.5 w-24 animate-pulse rounded bg-surface-2" />
        </div>
        <div className="divide-y divide-border">
          {[0, 1, 2].map((index) => (
            <div key={index} className="flex items-center justify-between gap-4 px-4 py-3.5">
              <div className="flex items-center gap-3">
                <div className="size-7 animate-pulse rounded-full bg-surface-2" />
                <div className="h-4 w-28 animate-pulse rounded bg-surface-2" />
              </div>
              <div className="flex items-center gap-2">
                <div className="h-7 w-24 animate-pulse rounded bg-surface-2" />
                <div className="h-7 w-20 animate-pulse rounded bg-surface-2" />
              </div>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}

function AddUserCard({ onCreated, onCancel }: { onCreated: (username: string) => void; onCancel: () => void }) {
  const create = useCreateUser();
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const failure = create.error instanceof ApiError ? create.error.message : null;
  const ready = username.trim().length > 0 && password.length > 0;

  return (
    <form
      className="overflow-hidden rounded-lg border border-border bg-bg"
      onSubmit={(event) => {
        event.preventDefault();
        if (!ready) return;
        const nextName = username.trim();
        create.mutate(
          { username: nextName, password },
          {
            onSuccess: () => {
              setUsername("");
              setPassword("");
              onCreated(nextName);
            },
          },
        );
      }}
    >
      <div className="flex items-center justify-between gap-2 border-b border-border bg-surface-2/40 px-4 py-2.5">
        <div className="flex items-center gap-2">
          <UserPlus className="size-3.5 text-faint" aria-hidden="true" />
          <h2 className="m-0 text-[13px] font-medium text-fg">Add user</h2>
          <span className="inline-flex h-4.5 items-center rounded-full border border-border bg-bg px-2 font-mono text-[10.5px] text-muted">
            viewer
          </span>
        </div>
        <Button
          type="button"
          variant="ghost"
          size="icon"
          className="size-6 text-muted hover:text-fg"
          aria-label="Close add user form"
          onClick={onCancel}
        >
          <X className="size-3.5" aria-hidden="true" />
        </Button>
      </div>

      <div className="grid grid-cols-2 gap-4 p-4 [@media(max-width:820px)]:grid-cols-1">
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="new-username" className="text-[12px] font-medium text-fg-2">
            Username
          </Label>
          <Input
            id="new-username"
            autoComplete="off"
            autoFocus
            placeholder="alice"
            value={username}
            onChange={(event) => setUsername(event.target.value)}
            className="h-8 bg-bg text-[12.5px]"
          />
        </div>

        <div className="flex flex-col gap-1.5">
          <Label htmlFor="new-password" className="text-[12px] font-medium text-fg-2">
            Initial password
          </Label>
          <Input
            id="new-password"
            type="password"
            autoComplete="new-password"
            placeholder="Temporary password"
            value={password}
            onChange={(event) => setPassword(event.target.value)}
            className="h-8 bg-bg text-[12.5px]"
          />
        </div>
      </div>

      <div className="flex flex-wrap items-center justify-between gap-3 border-t border-border bg-surface-2/30 px-4 py-2.5">
        <p className="m-0 text-[11.5px] text-muted">
          New accounts start as <span className="font-mono text-fg-2">viewer</span> and can be promoted below.
        </p>
        <div className="flex items-center gap-2">
          <Button type="button" variant="ghost" size="sm" className="h-8 text-[12px]" onClick={onCancel}>
            Cancel
          </Button>
          <Button
            type="submit"
            variant="primary"
            size="sm"
            className="h-8 gap-1.5"
            disabled={!ready || create.isPending}
          >
            {create.isPending ? (
              <LoaderCircle className="size-3.5 motion-safe:animate-spin" aria-hidden="true" />
            ) : (
              <UserPlus className="size-3.5" aria-hidden="true" />
            )}
            Create user
          </Button>
        </div>
      </div>

      {failure ? (
        <p className="m-0 border-t border-border bg-surface-2/60 px-4 py-2 text-[12px] text-red" role="alert">
          {failure}
        </p>
      ) : null}
    </form>
  );
}

function UserListRow({
  user,
  isSelf,
  canAct,
  onNotice,
}: {
  user: UserRow;
  isSelf: boolean;
  canAct: boolean;
  onNotice: (message: string) => void;
}) {
  const roleAction = useUserAction();
  const passwordAction = useUserAction();
  const toggleAction = useUserAction();

  const [role, setRole] = useState<UserRow["role"]>(user.role);
  const [resetOpen, setResetOpen] = useState(false);
  const [password, setPassword] = useState("");

  useEffect(() => {
    setRole(user.role);
  }, [user.role]);

  const roleChanged = role !== user.role;
  const editable = canAct && !isSelf;
  const rowGrid = canAct ? ROW_GRID_ADMIN : ROW_GRID_READONLY;
  const mobileIndent = canAct ? "[@media(max-width:1024px)]:pl-10" : "[@media(max-width:820px)]:pl-10";

  const rowError =
    (roleAction.error instanceof ApiError && roleAction.error.message) ||
    (passwordAction.error instanceof ApiError && passwordAction.error.message) ||
    (toggleAction.error instanceof ApiError && toggleAction.error.message) ||
    null;

  return (
    <li className="px-4 py-3 transition-colors duration-120 ease-quiet hover:bg-surface-2/40">
      <div className={rowGrid}>
        <div className="flex min-w-0 items-center gap-3">
          <span
            className={`grid size-7 shrink-0 place-items-center rounded-full text-[11px] font-semibold ${
              user.disabled ? "bg-surface-2 text-faint" : "bg-surface-3 text-fg-2"
            }`}
            aria-hidden="true"
          >
            {user.username.slice(0, 1).toUpperCase()}
          </span>
          <div className="flex min-w-0 items-center gap-2">
            <span
              className={`truncate font-mono text-[13px] font-medium ${
                user.disabled ? "text-muted line-through" : "text-fg"
              }`}
            >
              {user.username}
            </span>
            {isSelf ? (
              <span className="inline-flex h-4.5 shrink-0 items-center rounded-full border border-border bg-surface-2 px-1.5 font-mono text-[10px] text-muted">
                you
              </span>
            ) : null}
          </div>
        </div>

        <div className={`min-w-0 ${mobileIndent}`}>
          {user.disabled ? (
            <StatusDot lifecycle="failed">Disabled</StatusDot>
          ) : (
            <StatusDot lifecycle="running">Active</StatusDot>
          )}
        </div>

        <div className={`flex min-w-0 items-center gap-1.5 ${mobileIndent}`}>
          {editable ? (
            <>
              <Select
                value={role}
                disabled={roleAction.isPending}
                onValueChange={(value) => {
                  roleAction.reset();
                  setRole(value as UserRow["role"]);
                }}
              >
                <SelectTrigger aria-label={`Role for ${user.username}`} className="h-7 w-26 shrink-0 bg-bg text-[12px]">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {ROLES.map((name) => (
                    <SelectItem key={name} value={name}>
                      {name}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
              {roleChanged ? (
                <>
                  <Button
                    type="button"
                    variant="primary"
                    size="sm"
                    className="h-7 shrink-0 gap-1 px-2 text-[11.5px]"
                    disabled={roleAction.isPending}
                    onClick={() =>
                      roleAction.mutate(
                        { name: user.username, action: "role", role },
                        {
                          onSuccess: () => onNotice(`Updated ${user.username} to ${role}.`),
                        },
                      )
                    }
                  >
                    {roleAction.isPending ? (
                      <LoaderCircle className="size-3 motion-safe:animate-spin" aria-hidden="true" />
                    ) : (
                      <Check className="size-3" aria-hidden="true" />
                    )}
                    Save
                  </Button>
                  <Button
                    type="button"
                    variant="ghost"
                    size="icon"
                    className="size-7 shrink-0 text-muted hover:text-fg"
                    aria-label={`Revert role for ${user.username}`}
                    disabled={roleAction.isPending}
                    onClick={() => setRole(user.role)}
                  >
                    <X className="size-3.5" aria-hidden="true" />
                  </Button>
                </>
              ) : null}
            </>
          ) : (
            <span
              title={isSelf ? "You cannot change your own role." : undefined}
              className="inline-flex h-7 items-center gap-1.5 rounded-control border border-border bg-surface-2/60 px-2.5 font-mono text-[11.5px] text-fg-2"
            >
              <Shield className="size-3 text-faint" aria-hidden="true" />
              {user.role}
            </span>
          )}
        </div>

        {canAct ? (
          <div className="flex items-center justify-end gap-1 whitespace-nowrap [@media(max-width:1024px)]:justify-start [@media(max-width:1024px)]:border-t [@media(max-width:1024px)]:border-border/60 [@media(max-width:1024px)]:pl-10 [@media(max-width:1024px)]:pt-2">
            {isSelf ? (
              <span className="font-mono text-[11px] text-faint">Current session</span>
            ) : (
              <>
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  className={`h-7 gap-1.5 px-2 text-[12px] ${
                    resetOpen ? "bg-surface-2 text-fg" : "text-muted hover:text-fg"
                  }`}
                  aria-expanded={resetOpen}
                  onClick={() => {
                    passwordAction.reset();
                    setPassword("");
                    setResetOpen((open) => !open);
                  }}
                >
                  <KeyRound className="size-3.5" aria-hidden="true" />
                  Reset password
                </Button>
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  className={`h-7 gap-1.5 px-2 text-[12px] ${
                    user.disabled ? "text-fg-2 hover:text-fg" : "text-muted hover:text-red"
                  }`}
                  disabled={toggleAction.isPending}
                  onClick={() =>
                    toggleAction.mutate(
                      { name: user.username, action: "toggle" },
                      {
                        onSuccess: () =>
                          onNotice(user.disabled ? `Enabled ${user.username}.` : `Disabled ${user.username}.`),
                      },
                    )
                  }
                >
                  {toggleAction.isPending ? (
                    <LoaderCircle className="size-3.5 motion-safe:animate-spin" aria-hidden="true" />
                  ) : user.disabled ? (
                    <UserCheck className="size-3.5" aria-hidden="true" />
                  ) : (
                    <UserX className="size-3.5" aria-hidden="true" />
                  )}
                  {user.disabled ? "Enable" : "Disable"}
                </Button>
              </>
            )}
          </div>
        ) : null}
      </div>

      {resetOpen && editable ? (
        <form
          className="mt-3 flex flex-wrap items-center gap-2 rounded-control border border-border bg-surface-2/40 p-2.5"
          onSubmit={(event) => {
            event.preventDefault();
            if (password.length === 0 || passwordAction.isPending) return;
            passwordAction.mutate(
              { name: user.username, action: "password", password },
              {
                onSuccess: () => {
                  setPassword("");
                  setResetOpen(false);
                  onNotice(`Reset password for ${user.username}.`);
                },
              },
            );
          }}
        >
          <Label htmlFor={`reset-${user.username}`} className="text-[12px] font-medium text-muted">
            New password
          </Label>
          <Input
            id={`reset-${user.username}`}
            type="password"
            autoComplete="new-password"
            autoFocus
            placeholder={`Set password for ${user.username}`}
            value={password}
            onChange={(event) => setPassword(event.target.value)}
            className="h-7 min-w-48 max-w-[18rem] flex-1 bg-bg text-[12px]"
          />
          <div className="flex items-center gap-1.5">
            <Button
              type="submit"
              variant="primary"
              size="sm"
              className="h-7 gap-1.5 px-2.5 text-[12px]"
              disabled={password.length === 0 || passwordAction.isPending}
            >
              {passwordAction.isPending ? (
                <LoaderCircle className="size-3.5 motion-safe:animate-spin" aria-hidden="true" />
              ) : (
                <KeyRound className="size-3.5" aria-hidden="true" />
              )}
              Update
            </Button>
            <Button
              type="button"
              variant="ghost"
              size="sm"
              className="h-7 px-2 text-[12px] text-muted hover:text-fg"
              onClick={() => {
                setPassword("");
                setResetOpen(false);
              }}
            >
              Cancel
            </Button>
          </div>
        </form>
      ) : null}

      {rowError ? (
        <p className="m-0 mt-2 text-[11.5px] text-red" role="alert">
          {rowError}
        </p>
      ) : null}
    </li>
  );
}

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
