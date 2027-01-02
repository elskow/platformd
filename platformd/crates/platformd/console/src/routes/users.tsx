import { useMemo, useState } from "react";
import { UserPlus } from "@phosphor-icons/react";

import { useSession, useUsers } from "../api/hooks";
import { ApiError } from "../api/client";
import { AddUserDialog } from "@/components/users/AddUserDialog";
import { UserListRow } from "@/components/users/UserListRow";
import { UsersSkeleton } from "@/components/users/UsersSkeleton";
import type { UserFilter } from "@/components/users/filters";
import { ROW_GRID_ADMIN, ROW_GRID_READONLY } from "@/components/users/row-grid";
import { PageActions, PageHead, PageStack, PageSub, RetryEmpty } from "@/components/page";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { NoMatchesState, SearchInput, SegmentedFilter } from "@/components/ui/filter-bar";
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
      return (
        user.username.toLowerCase().includes(needle) || user.role.toLowerCase().includes(needle)
      );
    });
  }, [allUsers, query, filter]);

  const isFiltering = query.trim() !== "" || filter !== "all";
  const showToolbar = allUsers.length > 4 || stats.disabled > 0 || isFiltering;
  const rowGrid = canAct ? ROW_GRID_ADMIN : ROW_GRID_READONLY;

  const filters = useMemo(
    () => [
      { id: "all" as const, label: "All", count: stats.total },
      { id: "active" as const, label: "Active", count: stats.active },
      { id: "disabled" as const, label: "Disabled", count: stats.disabled },
    ],
    [stats],
  );

  const roleBreakdown = [
    stats.owners ? `${stats.owners} owner` : null,
    stats.operators ? `${stats.operators} operator` : null,
    stats.viewers ? `${stats.viewers} viewer` : null,
    stats.disabled ? `${stats.disabled} disabled` : null,
  ]
    .filter(Boolean)
    .join(" · ");

  return (
    <PageStack viewportFit>
      <PageHead className="shrink-0">
        <div className="min-w-0 flex-1">
          <div className="flex items-center justify-between gap-3">
            <h1>Users</h1>
            {canAct ? (
              <PageActions className="shrink-0">
                <Button
                  type="button"
                  variant="primary"
                  size="sm"
                  className="sm:h-8 sm:px-3 sm:text-[13px]"
                  onClick={() => setAdding(true)}
                >
                  <UserPlus aria-hidden="true" />
                  Add user
                </Button>
              </PageActions>
            ) : null}
          </div>
          <PageSub>Manage console access, roles, and account credentials.</PageSub>
        </div>
      </PageHead>

      {canAct ? (
        <AddUserDialog
          open={adding}
          onOpenChange={setAdding}
          onCreated={(username) => {
            toast.success(`Created user ${username} as viewer.`);
          }}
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
          {showToolbar ? (
            <div className="flex shrink-0 flex-wrap items-center justify-between gap-3">
              <SearchInput
                value={query}
                onValueChange={setQuery}
                placeholder="Filter by username or role…"
                ariaLabel="Filter by username or role"
              />
              <SegmentedFilter
                ariaLabel="Filter by status"
                mobileSelectLabel="Status"
                options={filters}
                value={filter}
                onValueChange={setFilter}
              />
            </div>
          ) : null}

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
            <Card className="flex min-h-0 flex-col overflow-hidden" role="table" aria-label="Users">
              <div className="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2/50 px-4 py-2.5">
                <div className="flex items-center gap-2">
                  <h2 className="m-0 text-[13px] font-semibold tracking-[-0.01em] text-fg">
                    Accounts
                  </h2>
                  <Badge variant="neutral" className="bg-surface font-mono tabular-nums">
                    {filteredUsers.length}
                  </Badge>
                </div>
                <span className="font-mono text-[12px] text-faint">
                  {isFiltering ? `Showing ${filteredUsers.length} of ${stats.total}` : roleBreakdown}
                </span>
              </div>

              <div role="rowgroup" className="shrink-0">
                <div
                  role="row"
                  className={`${rowGrid} border-b border-border bg-surface-2/30 px-4 py-2 text-[11px] font-medium uppercase tracking-[0.05em] text-faint ${
                    canAct ? "[@media(max-width:1024px)]:hidden" : "[@media(max-width:820px)]:hidden"
                  }`}
                >
                  <span role="columnheader">User</span>
                  <span role="columnheader">Status</span>
                  <span role="columnheader">Role</span>
                  {canAct ? <span role="columnheader" className="text-right">Actions</span> : null}
                </div>
              </div>

              <ul
                role="rowgroup"
                className="sheet-scroll m-0 min-h-0 flex-1 list-none divide-y divide-border overflow-y-auto p-0"
              >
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
