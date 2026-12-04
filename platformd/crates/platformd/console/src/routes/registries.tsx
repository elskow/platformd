import { useMemo, useState } from "react";
import { CheckCircle2, Container, Plus, Search, X } from "lucide-react";

import { useSession, useRegistries } from "../api/hooks";
import { ApiError } from "../api/client";
import { AddRegistryCard } from "@/components/registries/AddRegistryCard";
import { RegistriesSkeleton } from "@/components/registries/RegistriesSkeleton";
import { RegistryRow } from "@/components/registries/RegistryRow";
import { ROW_GRID_ADMIN, ROW_GRID_READONLY } from "@/components/registries/row-grid";
import { EmptyState, PageActions, PageHead, PageSub, RetryEmpty } from "@/components/page";
import { Button } from "@/components/ui/button";

export function RegistriesPage() {
  const session = useSession();
  const registries = useRegistries();
  const canAct = session.data?.role === "owner";

  const [query, setQuery] = useState("");
  const [adding, setAdding] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);

  const hosts = registries.data?.hosts ?? [];

  const filteredHosts = useMemo(() => {
    const needle = query.trim().toLowerCase();
    if (!needle) return hosts;
    return hosts.filter((host) => host.toLowerCase().includes(needle));
  }, [hosts, query]);

  const rowGrid = canAct ? ROW_GRID_ADMIN : ROW_GRID_READONLY;
  const isFiltering = query.trim() !== "";

  return (
    <div className="flex flex-col gap-6">
      <PageHead>
        <div>
          <h1>Registries</h1>
          <PageSub>Private container registry credentials stored locally on this node for image pulls.</PageSub>
        </div>
        {canAct ? (
          <PageActions>
            <Button
              type="button"
              variant={adding ? "ghost" : "primary"}
              className={adding ? "border border-border" : undefined}
              onClick={() => setAdding((open) => !open)}
            >
              {adding ? <X aria-hidden="true" /> : <Plus aria-hidden="true" />}
              {adding ? "Close" : "Add registry"}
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
        <AddRegistryCard
          onSaved={(savedHost) => {
            setAdding(false);
            setNotice(`Saved credentials for ${savedHost}.`);
          }}
          onCancel={() => setAdding(false)}
        />
      ) : null}

      {registries.isPending ? (
        <RegistriesSkeleton />
      ) : registries.isError ? (
        <RetryEmpty
          message={registries.error instanceof ApiError ? registries.error.message : "Could not load registries."}
          onRetry={() => void registries.refetch()}
        />
      ) : hosts.length === 0 ? (
        <EmptyState
          title="No registries configured"
          icon={<Container aria-hidden="true" className="size-6" />}
          hint="Add credentials when an app needs to pull images from a private container host."
          action={
            canAct && !adding ? (
              <Button type="button" variant="primary" onClick={() => setAdding(true)}>
                <Plus aria-hidden="true" />
                Add registry
              </Button>
            ) : undefined
          }
        />
      ) : (
        <>
          <div className="relative max-w-md">
            <Search
              className="pointer-events-none absolute left-3 top-1/2 size-3.5 -translate-y-1/2 text-faint"
              aria-hidden="true"
            />
            <input
              type="search"
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder="Filter registry hosts..."
              aria-label="Filter registry hosts"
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

          {filteredHosts.length === 0 ? (
            <div className="flex flex-col items-center justify-center rounded-lg border border-dashed border-border bg-bg px-6 py-12 text-center">
              <p className="m-0 text-[13px] font-medium text-fg">No matching registries</p>
              <p className="m-0 mt-1 text-[12px] text-muted">Try adjusting your search query.</p>
              {isFiltering ? (
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  className="mt-3 border border-border"
                  onClick={() => setQuery("")}
                >
                  Clear filter
                </Button>
              ) : null}
            </div>
          ) : (
            <section className="overflow-hidden rounded-lg border border-border bg-bg">
              <div className="flex items-center justify-between gap-2 border-b border-border bg-surface-2/40 px-4 py-2.5">
                <div className="flex items-center gap-2">
                  <h2 className="m-0 text-[13px] font-medium tracking-[-0.01em] text-fg">Configured hosts</h2>
                  <span className="inline-flex h-4.5 min-w-4.5 items-center justify-center rounded-full border border-border bg-bg px-1.5 font-mono text-[10.5px] tabular-nums text-muted">
                    {filteredHosts.length}
                  </span>
                </div>
                <span className="font-mono text-[11px] text-faint">
                  {isFiltering ? `Showing ${filteredHosts.length} of ${hosts.length}` : "Local node store"}
                </span>
              </div>

              <div
                aria-hidden="true"
                className={`${rowGrid} border-b border-border bg-surface-2/20 px-4 py-1.5 text-[11px] font-medium text-faint [@media(max-width:820px)]:hidden`}
              >
                <span>Host</span>
                <span>Credentials</span>
                {canAct ? <span className="text-right">Actions</span> : null}
              </div>

              <ul className="m-0 list-none divide-y divide-border p-0">
                {filteredHosts.map((host) => (
                  <RegistryRow
                    key={host}
                    host={host}
                    canAct={canAct}
                    onRemoved={(removedHost) => setNotice(`Removed credentials for ${removedHost}.`)}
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
