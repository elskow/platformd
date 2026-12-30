import { useState } from "react";
import { ArrowSquareOut, CircleNotch, LinkSimple, Trash } from "@phosphor-icons/react";

import { ApiError } from "@/api/client";
import { useDeployForm, useSession } from "@/api/hooks";
import { useDeleteRoute, useRoutes, useSetRoute } from "@/api/project-hooks";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Skeleton } from "@/components/ui/skeleton";
import { useToast } from "@/components/ui/toast";
import { errorMessage } from "@/lib/errors";

export function RoutePanel({
  names,
  dnsSuffix,
  className,
}: {
  names: string[];
  dnsSuffix?: string;
  className?: string;
}) {
  const routes = useRoutes();
  const session = useSession();
  const canOperate = session.data?.can_operate ?? false;
  const deployForm = useDeployForm(canOperate);
  const save = useSetRoute();
  const remove = useDeleteRoute();
  const toast = useToast();
  const [drafts, setDrafts] = useState<Record<string, string>>({});

  const effectiveSuffix = dnsSuffix || deployForm.data?.dns_suffix || "";

  const routeByName = new Map((routes.data?.routes ?? []).map((row) => [row.name, row]));
  const pendingName = save.isPending ? save.variables?.name : remove.isPending ? remove.variables : null;

  const clearDraft = (name: string) => {
    setDrafts((previous) => {
      if (!(name in previous)) return previous;
      const next = { ...previous };
      delete next[name];
      return next;
    });
  };

  const saveRoute = (name: string, host?: string) => {
    save.mutate(
      { name, host },
      {
        onSuccess: () => {
          clearDraft(name);
          toast.success(
            host === undefined
              ? `Enabled the default route for ${name}.`
              : host
                ? `Saved the route for ${name}.`
                : `Cleared the route for ${name}.`,
          );
        },
        onError: (error) => toast.error(errorMessage(error, `Could not save the route for ${name}.`)),
      },
    );
  };

  const removeRoute = (name: string) => {
    remove.mutate(name, {
      onSuccess: () => {
        clearDraft(name);
        toast.success(`Disabled the public route for ${name}.`);
      },
      onError: (error) => toast.error(errorMessage(error, `Could not disable the route for ${name}.`)),
    });
  };

  if (names.length === 0) return null;

  if (routes.isPending) {
    return (
      <Card id="routes" className={`scroll-mt-16 ${className ?? ""}`} role="status" aria-busy="true">
        <span className="sr-only">Loading routes</span>
        <CardHeader>
          <CardTitle>Routes</CardTitle>
          <span className="font-mono text-[11px] text-faint">auto-routed</span>
        </CardHeader>
        <CardContent className="pt-3">
          <Skeleton className="h-3 w-full max-w-md" />
          <div className="mt-3 divide-y divide-border">
            {[0, 1].map((index) => (
              <div key={index} className="grid gap-2 py-3 sm:grid-cols-[minmax(8rem,0.8fr)_minmax(0,1.5fr)_auto] sm:items-end">
                <Skeleton className="h-4 w-24" />
                <Skeleton className="h-8 w-full" />
                <div className="flex items-center gap-1.5">
                  <Skeleton className="h-7 w-16" />
                  <Skeleton className="h-7 w-20" />
                </div>
              </div>
            ))}
          </div>
        </CardContent>
      </Card>
    );
  }

  return (
    <Card id="routes" className={`scroll-mt-16 ${className ?? ""}`}>
      <CardHeader>
        <CardTitle>Routes</CardTitle>
        <span className="font-mono text-[11px] text-faint">auto-routed</span>
      </CardHeader>
      <CardContent className="pt-3">
        <p className="m-0 text-[12px] leading-relaxed text-muted">
          Web apps are auto-routed at <code className="font-mono text-fg-2">&lt;app&gt;.&lt;suffix&gt;</code> by default.
          Set a custom host or disable the route to keep it internal.
        </p>

        {!canOperate ? (
          <p className="m-0 mt-1 text-[12px] text-muted">Read-only: managing routes requires the operator role.</p>
        ) : null}

        {routes.isError ? (
          <p role="alert" className="m-0 mt-2 text-[12px] text-red">
            {routes.error instanceof ApiError ? routes.error.message : "Could not load routes."}
          </p>
        ) : null}

        <ul className="m-0 mt-2 list-none divide-y divide-border p-0">
          {names.map((name) => {
            const route = routeByName.get(name);
            const current = route?.host ?? "";
            const defaultHost = effectiveSuffix ? `${name}.${effectiveSuffix}` : "";
            const value = drafts[name] ?? current;
            const changed = value.trim() !== current;
            const busy = pendingName === name;
            const inputId = `route-host-${name}`;
            const showUseDefault = canOperate && (!route?.configured || (defaultHost !== "" && route.host !== defaultHost));

            return (
              <li
                key={name}
                className="grid min-w-0 gap-2 py-3 sm:grid-cols-[minmax(8rem,0.8fr)_minmax(0,1.5fr)_auto] sm:items-end"
              >
                <div className="min-w-0">
                  <div className="truncate font-mono text-[13px] text-fg">{name}</div>
                  {route?.configured ? (
                    <a
                      href={route.url}
                      target="_blank"
                      rel="noreferrer"
                      className="inline-flex max-w-full items-center gap-1 text-[12px] text-muted no-underline hover:text-fg hover:underline"
                    >
                      <LinkSimple aria-hidden="true" className="size-3 shrink-0" />
                      <span className="truncate">{route.host}</span>
                      <ArrowSquareOut aria-hidden="true" className="size-3 shrink-0" />
                    </a>
                  ) : (
                    <span className="text-[12px] text-faint">Not routed</span>
                  )}
                </div>

                <div className="min-w-0">
                  <label htmlFor={inputId} className="sr-only">
                    Host for {name}
                  </label>
                  <Input
                    id={inputId}
                    value={value}
                    placeholder={defaultHost || `${name}.<suffix>`}
                    spellCheck={false}
                    autoComplete="off"
                    disabled={!canOperate || busy}
                    className="h-8 bg-bg font-mono text-[12px]"
                    onChange={(event) =>
                      setDrafts((previous) => ({ ...previous, [name]: event.target.value }))
                    }
                    onKeyDown={(event) => {
                      if (event.key === "Enter") {
                        event.preventDefault();
                        if (changed && !busy && canOperate) saveRoute(name, value.trim());
                      }
                    }}
                  />
                </div>

                <div className="flex flex-wrap items-center gap-1.5">
                  {showUseDefault ? (
                    <Button
                      type="button"
                      size="sm"
                      variant="ghost"
                      disabled={busy || routes.isPending}
                      onClick={() => saveRoute(name, undefined)}
                    >
                      {busy && save.isPending && save.variables?.host === undefined ? (
                        <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
                      ) : null}
                      Use default
                    </Button>
                  ) : null}
                  <Button
                    type="button"
                    size="sm"
                    disabled={!canOperate || !changed || busy || routes.isPending}
                    onClick={() => saveRoute(name, value.trim())}
                  >
                    {busy && save.isPending && save.variables?.host !== undefined ? (
                      <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
                    ) : null}
                    Save
                  </Button>
                  <Button
                    type="button"
                    size="sm"
                    variant="dangerQuiet"
                    disabled={!canOperate || !route?.configured || busy}
                    onClick={() => removeRoute(name)}
                  >
                    {busy && remove.isPending ? (
                      <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
                    ) : (
                      <Trash aria-hidden="true" />
                    )}
                    Disable
                  </Button>
                </div>
              </li>
            );
          })}
        </ul>
      </CardContent>
    </Card>
  );
}
