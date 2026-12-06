import { useState } from "react";
import { ExternalLink, Link2, LoaderCircle, Trash2 } from "lucide-react";

import { ApiError } from "@/api/client";
import { useSession } from "@/api/hooks";
import { useDeleteRoute, useRoutes, useSetRoute } from "@/api/project-hooks";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";

export function RoutePanel({ names, className }: { names: string[]; className?: string }) {
  const routes = useRoutes();
  const session = useSession();
  const save = useSetRoute();
  const remove = useDeleteRoute();
  const [drafts, setDrafts] = useState<Record<string, string>>({});

  const canOperate = session.data?.can_operate ?? false;

  const routeByName = new Map((routes.data?.routes ?? []).map((row) => [row.name, row]));
  const pendingName = save.isPending ? save.variables?.name : remove.isPending ? remove.variables : null;
  const failure =
    save.error instanceof ApiError
      ? save.error.message
      : remove.error instanceof ApiError
        ? remove.error.message
        : null;

  if (names.length === 0) return null;

  return (
    <Card id="routes" className={`scroll-mt-16 ${className ?? ""}`}>
      <CardHeader>
        <CardTitle>Routes</CardTitle>
        <span className="font-mono text-[11px] text-muted">opt-in</span>
      </CardHeader>
      <CardContent className="pt-3">
        <p className="m-0 text-[12px] leading-relaxed text-muted">
          A web app gets a public host only when a route exists. Leave a host empty or remove the route to take it
          offline.
        </p>

        {!canOperate ? (
          <p className="m-0 mt-1 text-[11.5px] text-muted">Read-only: managing routes requires the operator role.</p>
        ) : null}

        {routes.isError ? (
          <p role="alert" className="m-0 mt-2 text-[12px] text-red">
            {routes.error instanceof ApiError ? routes.error.message : "Could not load routes."}
          </p>
        ) : null}

        {failure ? (
          <p role="alert" className="m-0 mt-2 text-[12px] text-red">
            {failure}
          </p>
        ) : null}

        <ul className="m-0 mt-2 list-none divide-y divide-border p-0">
          {names.map((name) => {
            const route = routeByName.get(name);
            const current = route?.host ?? "";
            const value = drafts[name] ?? current;
            const changed = value.trim() !== current;
            const busy = pendingName === name;
            const inputId = `route-host-${name}`;

            return (
              <li
                key={name}
                className="grid min-w-0 gap-2 py-3 sm:grid-cols-[minmax(8rem,0.8fr)_minmax(0,1.5fr)_auto] sm:items-end"
              >
                <div className="min-w-0">
                  <div className="truncate font-mono text-[12.5px] text-fg">{name}</div>
                  {route?.configured ? (
                    <a
                      href={route.url}
                      target="_blank"
                      rel="noreferrer"
                      className="inline-flex max-w-full items-center gap-1 text-[11.5px] text-muted no-underline hover:text-fg hover:underline"
                    >
                      <Link2 aria-hidden="true" className="size-3 shrink-0" />
                      <span className="truncate">{route.host}</span>
                      <ExternalLink aria-hidden="true" className="size-3 shrink-0" />
                    </a>
                  ) : (
                    <span className="text-[11.5px] text-faint">Not routed</span>
                  )}
                </div>

                <div className="min-w-0">
                  <label htmlFor={inputId} className="sr-only">
                    Host for {name}
                  </label>
                  <Input
                    id={inputId}
                    value={value}
                    placeholder={`${name}.<suffix>`}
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
                        if (changed && !busy && canOperate) save.mutate({ name, host: value.trim() });
                      }
                    }}
                  />
                </div>

                <div className="flex items-center gap-1.5">
                  <Button
                    type="button"
                    size="sm"
                    disabled={!canOperate || !changed || busy || routes.isPending}
                    onClick={() => save.mutate({ name, host: value.trim() })}
                  >
                    {busy && save.isPending ? (
                      <LoaderCircle aria-hidden="true" className="motion-safe:animate-spin" />
                    ) : null}
                    Save
                  </Button>
                  <Button
                    type="button"
                    size="sm"
                    variant="dangerQuiet"
                    disabled={!canOperate || !route?.configured || busy}
                    onClick={() => remove.mutate(name)}
                  >
                    {busy && remove.isPending ? (
                      <LoaderCircle aria-hidden="true" className="motion-safe:animate-spin" />
                    ) : (
                      <Trash2 aria-hidden="true" />
                    )}
                    Remove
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
