import { useMemo, useState } from "react";
import { Package, Plus } from "@phosphor-icons/react";

import { useSession, useRegistries } from "../api/hooks";
import { ApiError } from "../api/client";
import { AddRegistryDialog } from "@/components/registries/AddRegistryDialog";
import { RegistriesSkeleton } from "@/components/registries/RegistriesSkeleton";
import { RegistryRow } from "@/components/registries/RegistryRow";
import { ROW_GRID_ADMIN, ROW_GRID_READONLY } from "@/components/registries/row-grid";
import { EmptyState, PageActions, PageHead, PageStack, PageSub, RetryEmpty } from "@/components/page";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { NoMatchesState, SearchInput } from "@/components/ui/filter-bar";
import { useToast } from "@/components/ui/toast";

export function RegistriesPage() {
  const session = useSession();
  const registries = useRegistries();
  const toast = useToast();
  const canAct = session.data?.role === "owner";

  const [query, setQuery] = useState("");
  const [adding, setAdding] = useState(false);

  const hosts = registries.data?.hosts ?? [];

  const filteredHosts = useMemo(() => {
    const needle = query.trim().toLowerCase();
    if (!needle) return hosts;
    return hosts.filter((host) => host.toLowerCase().includes(needle));
  }, [hosts, query]);

  const rowGrid = canAct ? ROW_GRID_ADMIN : ROW_GRID_READONLY;
  const isFiltering = query.trim() !== "";

  return (
    <PageStack viewportFit>
      <PageHead className="shrink-0">
        <div className="min-w-0 flex-1">
          <div className="flex items-center justify-between gap-3">
            <h1>Registries</h1>
            {canAct ? (
              <PageActions className="shrink-0">
                <Button
                  type="button"
                  variant="primary"
                  size="sm"
                  className="sm:h-8 sm:px-3 sm:text-[13px]"
                  onClick={() => setAdding(true)}
                >
                  <Plus aria-hidden="true" />
                  Add registry
                </Button>
              </PageActions>
            ) : null}
          </div>
          <PageSub>Private container registry credentials stored locally on this node for image pulls.</PageSub>
        </div>
      </PageHead>

      {canAct ? (
        <AddRegistryDialog
          open={adding}
          onOpenChange={setAdding}
          onSaved={(savedHost) => {
            toast.success(`Saved credentials for ${savedHost}.`);
          }}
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
          icon={<Package aria-hidden="true" className="size-6" />}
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
          {hosts.length > 4 || isFiltering ? (
            <SearchInput
              className="max-w-md flex-none shrink-0"
              value={query}
              onValueChange={setQuery}
              placeholder="Filter registry hosts…"
              ariaLabel="Filter registry hosts"
            />
          ) : null}

          {filteredHosts.length === 0 ? (
            <NoMatchesState
              title="No matching registries"
              hint="Try adjusting your search query."
              onClear={isFiltering ? () => setQuery("") : undefined}
              clearLabel="Clear filter"
            />
          ) : (
            <Card className="flex min-h-0 flex-1 flex-col overflow-hidden">
              <div className="flex shrink-0 items-center justify-between gap-2 border-b border-border bg-surface-2/50 px-4 py-2.5">
                <div className="flex items-center gap-2">
                  <h2 className="m-0 text-[13px] font-semibold tracking-[-0.01em] text-fg">Configured hosts</h2>
                  <Badge variant="neutral" className="bg-surface font-mono tabular-nums">
                    {filteredHosts.length}
                  </Badge>
                </div>
                <span className="font-mono text-[11px] text-faint">
                  {isFiltering ? `Showing ${filteredHosts.length} of ${hosts.length}` : ""}
                </span>
              </div>

              <div
                aria-hidden="true"
                className={`${rowGrid} shrink-0 border-b border-border bg-surface-2/30 px-4 py-2 text-[11px] font-medium uppercase tracking-[0.05em] text-faint [@media(max-width:820px)]:hidden`}
              >
                <span>Host</span>
                <span>Credentials</span>
                {canAct ? <span className="text-right">Actions</span> : null}
              </div>

              <ul className="sheet-scroll m-0 min-h-0 flex-1 list-none divide-y divide-border overflow-y-auto p-0">
                {filteredHosts.map((host) => (
                  <RegistryRow
                    key={host}
                    host={host}
                    canAct={canAct}
                    onRemoved={(removedHost) => toast.success(`Removed credentials for ${removedHost}.`)}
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
