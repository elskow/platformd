import { useEffect, useState } from "react";
import { Check, KeyRound, LoaderCircle, Shield, UserCheck, UserX, X } from "lucide-react";

import { useUserAction } from "../../api/hooks";
import type { UserRow } from "../../api/client";
import { StatusDot } from "../status-dot";
import { Button } from "../ui/button";
import { Input } from "../ui/input";
import { Label } from "../ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "../ui/select";
import { useToast } from "../ui/toast";
import { errorMessage } from "@/lib/errors";
import { ROLES } from "./filters";
import { ROW_GRID_ADMIN, ROW_GRID_READONLY } from "./row-grid";

export function UserListRow({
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
  const toast = useToast();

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
              <span className="inline-flex h-4.5 shrink-0 items-center rounded-full border border-border bg-surface-2 px-1.5 font-mono text-[11px] text-muted">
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
                    className="h-7 shrink-0 gap-1 px-2 text-[12px]"
                    disabled={roleAction.isPending}
                    onClick={() =>
                      roleAction.mutate(
                        { name: user.username, action: "role", role },
                        {
                          onSuccess: () => onNotice(`Updated ${user.username} to ${role}.`),
                          onError: (error) => toast.error(errorMessage(error, `Could not update ${user.username}.`)),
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
              className="inline-flex h-7 items-center gap-1.5 rounded-control border border-border bg-surface-2/60 px-2.5 font-mono text-[12px] text-fg-2"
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
                        onError: (error) =>
                          toast.error(
                            errorMessage(
                              error,
                              user.disabled ? `Could not enable ${user.username}.` : `Could not disable ${user.username}.`,
                            ),
                          ),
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
                onError: (error) => toast.error(errorMessage(error, `Could not reset the password for ${user.username}.`)),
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
            placeholder="Min 10 characters"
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
    </li>
  );
}
