import { useMemo, useState } from "react";
import { Shield, UserMinus, UserPlus, Users, X } from "@phosphor-icons/react";

import { useSession, useUsers } from "../api/hooks";
import { ApiError } from "../api/client";
import { AddUserCard } from "@/components/users/AddUserCard";
import { UserListRow } from "@/components/users/UserListRow";
import { UsersSkeleton } from "@/components/users/UsersSkeleton";
import type { UserFilter } from "@/components/users/filters";
import { ROW_GRID_ADMIN, ROW_GRID_READONLY } from "@/components/users/row-grid";
import { PageActions, PageHead, PageStack, PageSub, RetryEmpty } from "@/components/page";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { NoMatchesState, SearchInput, SegmentedFilter } from "@/components/ui/filter-bar";
import { StatCell, StatStrip } from "@/components/ui/stat-strip";
import { useToast } from "@/components/ui/toast";

export function UsersPage() {
  const session = useSession();
  const users = useUsers();
  const toast = useToast();
  const canAct = session.data?.role === "owner";
  const me = session.data?.user;

  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<UserFilter>("all");
  const [adding, setAdding] = useState(false);

  const allUsers = users.data?.users ?? [];

  const stats = useMemo(() => {
    const disabled = allUsers.filter((user) => user.disabled).length;
    const active = allUsers.length - disabled;
    const owners = allUsers.filter((user) => user.role === "owner").length;
    const operators = allUsers.filter((user) => user.role === "operator").length;
    const viewers = allUsers.length - owners - operators;
    return { total: allUsers.length, active, disabled, owners, operators, viewers };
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

  const filters = useMemo(
    () => [
      { id: "all" as const, label: "All", count: stats.total },
      { id: "active" as const, label: "Active", count: stats.active },
      { id: "disabled" as const, label: "Disabled", count: stats.disabled },
    ],
    [stats],
  );

  return (
    <PageStack>
      <PageHead>
        <div>
          <h1>Users</h1>
          <PageSub>Manage console access, roles, and account credentials.</PageSub>
        </div>
        {canAct ? (
          <PageActions>
            <Button
              type="button"
              variant={adding ? "default" : "primary"}
              onClick={() => setAdding((open) => !open)}
            >
              {adding ? <X aria-hidden="true" weight="bold" /> : <UserPlus aria-hidden="true" />}
              {adding ? "Close" : "Add user"}
            </Button>
          </PageActions>
        ) : null}
      </PageHead>

      {adding && canAct ? (
        <AddUserCard
          onCreated={(username) => {
            setAdding(false);
            toast.success(`Created user ${username} as viewer.`);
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
          <StatStrip cols={3}>
            <StatCell
              label="Total users"
              icon={Users}
              value={stats.total}
              detail={`${stats.active} active${stats.disabled > 0 ? ` · ${stats.disabled} disabled` : ""}`}
            />

            <StatCell
              label="Privileged roles"
              icon={Shield}
              value={stats.owners + stats.operators}
              detail={`${stats.owners} owner · ${stats.operators} operator · ${stats.viewers} viewer`}
            />

            <StatCell
              label="Disabled"
              icon={UserMinus}
              tone={stats.disabled > 0 ? "danger" : "default"}
              value={stats.disabled}
              detail={stats.disabled > 0 ? "Blocked from signing in" : "All accounts can sign in"}
            />
          </StatStrip>

          <div className="flex flex-wrap items-center justify-between gap-3">
            <SearchInput
              value={query}
              onValueChange={setQuery}
              placeholder="Filter by username or role…"
              ariaLabel="Filter by username or role"
            />
            <SegmentedFilter
              ariaLabel="Filter by status"
              options={filters}
              value={filter}
              onValueChange={setFilter}
            />
          </div>

          {filteredUsers.length === 0 ? (
            <NoMatchesState
              title="No matching users"
              hint="Try adjusting your search query or status filter."
              onClear={
                isFiltering
                  ? () => {
                      setQuery("");
                      setFilter("all");
                    }
                  : undefined
              }
            />
          ) : (
            <Card>
              <div className="flex items-center justify-between gap-2 border-b border-border bg-surface-2/50 px-4 py-2.5">
                <div className="flex items-center gap-2">
                  <h2 className="m-0 text-[13px] font-semibold tracking-[-0.01em] text-fg">Accounts</h2>
                  <Badge variant="neutral" className="bg-surface font-mono tabular-nums">
                    {filteredUsers.length}
                  </Badge>
                </div>
                <span className="font-mono text-[11px] text-faint">
                  {isFiltering ? `Showing ${filteredUsers.length} of ${stats.total}` : ""}
                </span>
              </div>

              <div
                aria-hidden="true"
                className={`${rowGrid} border-b border-border bg-surface-2/25 px-4 py-2 text-[11px] font-medium uppercase tracking-[0.05em] text-faint ${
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
                    onNotice={(message) => toast.success(message)}
                  />
                ))}
              </ul>
            </Card>
          )}
        </>
      )}
    </PageStack>
  );
}
