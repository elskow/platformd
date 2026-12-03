import { useMemo, useState } from "react";
import { Check, CheckCircle2, Container, LoaderCircle, Lock, Plus, Search, ShieldCheck, Trash2, X } from "lucide-react";

import { useSession, useRegistries, useRegistryChange } from "../api/hooks";
import { ApiError } from "../api/client";
import { EmptyState, PageActions, PageHead, PageSub, RetryEmpty } from "@/components/page";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";

const COMMON_HOSTS = ["ghcr.io", "docker.io", "registry.gitlab.com", "gcr.io"] as const;

const ROW_GRID_ADMIN =
  "grid grid-cols-[minmax(0,1fr)_9.5rem_11.5rem] items-center gap-x-4 gap-y-2.5 [@media(max-width:820px)]:flex [@media(max-width:820px)]:flex-col [@media(max-width:820px)]:items-stretch";

const ROW_GRID_READONLY =
  "grid grid-cols-[minmax(0,1fr)_9.5rem] items-center gap-x-4 gap-y-2.5 [@media(max-width:820px)]:flex [@media(max-width:820px)]:flex-col [@media(max-width:820px)]:items-stretch";

function RegistriesSkeleton() {
  return (
    <div className="flex flex-col gap-6" aria-busy="true" aria-label="Loading registries">
      <div className="h-8 w-full max-w-md animate-pulse rounded-control bg-surface-2" />
      <div className="overflow-hidden rounded-lg border border-border bg-bg">
        <div className="border-b border-border bg-surface-2/40 px-4 py-3">
          <div className="h-3.5 w-32 animate-pulse rounded bg-surface-2" />
        </div>
        <div className="divide-y divide-border">
          {[0, 1, 2].map((index) => (
            <div key={index} className="flex items-center justify-between gap-4 px-4 py-3.5">
              <div className="flex items-center gap-3">
                <div className="size-7 animate-pulse rounded-control bg-surface-2" />
                <div className="h-4 w-36 animate-pulse rounded bg-surface-2" />
              </div>
              <div className="h-7 w-20 animate-pulse rounded bg-surface-2" />
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}

function AddRegistryCard({ onSaved, onCancel }: { onSaved: (host: string) => void; onCancel: () => void }) {
  const change = useRegistryChange();
  const [host, setHost] = useState("");
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [verify, setVerify] = useState(true);

  const failure = change.error instanceof ApiError ? change.error.message : null;
  const ready = host.trim().length > 0 && username.trim().length > 0 && password.length > 0;

  return (
    <form
      className="overflow-hidden rounded-lg border border-border bg-bg"
      onSubmit={(event) => {
        event.preventDefault();
        if (!ready) return;
        const trimmedHost = host.trim();
        change.mutate(
          { host: trimmedHost, username: username.trim(), password, verify },
          {
            onSuccess: () => {
              setHost("");
              setUsername("");
              setPassword("");
              onSaved(trimmedHost);
            },
          },
        );
      }}
    >
      <div className="flex items-center justify-between gap-2 border-b border-border bg-surface-2/40 px-4 py-2.5">
        <div className="flex items-center gap-2">
          <Container className="size-3.5 text-faint" aria-hidden="true" />
          <h2 className="m-0 text-[13px] font-medium text-fg">Add registry</h2>
          <span className="inline-flex h-4.5 items-center rounded-full border border-border bg-bg px-2 font-mono text-[10.5px] text-muted">
            write-only
          </span>
        </div>
        <Button
          type="button"
          variant="ghost"
          size="icon"
          className="size-6 text-muted hover:text-fg"
          aria-label="Close add registry form"
          onClick={onCancel}
        >
          <X className="size-3.5" aria-hidden="true" />
        </Button>
      </div>

      <div className="flex flex-col gap-4 p-4">
        <div className="grid grid-cols-3 gap-4 [@media(max-width:820px)]:grid-cols-1">
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="reg-host" className="text-[12px] font-medium text-fg-2">
              Host
            </Label>
            <Input
              id="reg-host"
              placeholder="ghcr.io"
              autoComplete="off"
              autoFocus
              value={host}
              onChange={(event) => setHost(event.target.value)}
              className="h-8 bg-bg font-mono text-[12.5px]"
            />
          </div>

          <div className="flex flex-col gap-1.5">
            <Label htmlFor="reg-user" className="text-[12px] font-medium text-fg-2">
              Username
            </Label>
            <Input
              id="reg-user"
              placeholder="robot$deploy"
              autoComplete="off"
              value={username}
              onChange={(event) => setUsername(event.target.value)}
              className="h-8 bg-bg text-[12.5px]"
            />
          </div>

          <div className="flex flex-col gap-1.5">
            <Label htmlFor="reg-password" className="text-[12px] font-medium text-fg-2">
              Password or token
            </Label>
            <Input
              id="reg-password"
              type="password"
              placeholder="ghp_••••••••"
              autoComplete="new-password"
              value={password}
              onChange={(event) => setPassword(event.target.value)}
              className="h-8 bg-bg text-[12.5px]"
            />
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          <span className="text-[11px] text-faint">Presets:</span>
          {COMMON_HOSTS.map((preset) => (
            <button
              key={preset}
              type="button"
              onClick={() => setHost(preset)}
              className={`rounded-control border px-1.5 py-px font-mono text-[11px] transition-colors duration-120 ease-quiet ${
                host.trim() === preset
                  ? "border-fg-2/40 bg-surface-2 text-fg"
                  : "border-border bg-bg text-muted hover:bg-surface-2/60 hover:text-fg"
              }`}
            >
              {preset}
            </button>
          ))}
        </div>
      </div>

      <div className="flex flex-wrap items-center justify-between gap-3 border-t border-border bg-surface-2/30 px-4 py-2.5">
        <label
          htmlFor="reg-verify"
          className="flex cursor-pointer items-center gap-2 text-[12px] text-fg-2 select-none"
        >
          <Checkbox id="reg-verify" checked={verify} onCheckedChange={(checked) => setVerify(checked === true)} />
          <span>Verify credentials before saving</span>
        </label>

        <div className="flex items-center gap-2">
          <Button type="button" variant="ghost" size="sm" className="h-8 text-[12px]" onClick={onCancel}>
            Cancel
          </Button>
          <Button
            type="submit"
            variant="primary"
            size="sm"
            className="h-8 gap-1.5"
            disabled={!ready || change.isPending}
          >
            {change.isPending ? (
              <LoaderCircle aria-hidden="true" className="size-3.5 motion-safe:animate-spin" />
            ) : (
              <Check aria-hidden="true" className="size-3.5" />
            )}
            Save credentials
          </Button>
        </div>
      </div>

      <div className="flex items-center gap-2 border-t border-border/60 bg-bg px-4 py-2 text-[11.5px] text-muted">
        <Lock className="size-3 shrink-0 text-faint" aria-hidden="true" />
        <span>Stored on this node only for image pulls. Credentials are never shown again after saving.</span>
      </div>

      {failure ? (
        <p className="m-0 border-t border-border bg-surface-2/60 px-4 py-2 text-[12px] text-red" role="alert">
          {failure}
        </p>
      ) : null}
    </form>
  );
}

function RegistryRow({
  host,
  canAct,
  onRemoved,
}: {
  host: string;
  canAct: boolean;
  onRemoved: (host: string) => void;
}) {
  const change = useRegistryChange();
  const [confirming, setConfirming] = useState(false);
  const failure = change.error instanceof ApiError ? change.error.message : null;
  const rowGrid = canAct ? ROW_GRID_ADMIN : ROW_GRID_READONLY;

  return (
    <li className="px-4 py-3 transition-colors duration-120 ease-quiet hover:bg-surface-2/40">
      <div className={rowGrid}>
        <div className="flex min-w-0 items-center gap-3">
          <span
            className="grid size-7 shrink-0 place-items-center rounded-control border border-border bg-surface-2/60 text-muted"
            aria-hidden="true"
          >
            <Container className="size-3.5" />
          </span>
          <span className="truncate font-mono text-[13px] font-medium text-fg">{host}</span>
        </div>

        <div className="min-w-0 [@media(max-width:820px)]:pl-10">
          <span className="inline-flex h-6 items-center gap-1.5 rounded-control border border-border bg-surface-2/60 px-2 font-mono text-[11px] text-muted">
            <ShieldCheck className="size-3 text-faint" aria-hidden="true" />
            Stored locally
          </span>
        </div>

        {canAct ? (
          <div className="flex items-center justify-end gap-1.5 whitespace-nowrap [@media(max-width:820px)]:justify-start [@media(max-width:820px)]:border-t [@media(max-width:820px)]:border-border/60 [@media(max-width:820px)]:pl-10 [@media(max-width:820px)]:pt-2">
            {confirming ? (
              <>
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  className="h-7 gap-1 border border-[color-mix(in_srgb,var(--color-red)_40%,var(--color-border))] bg-[color-mix(in_srgb,var(--color-red)_10%,transparent)] px-2 text-[12px] text-red hover:bg-[color-mix(in_srgb,var(--color-red)_16%,transparent)]"
                  disabled={change.isPending}
                  onClick={() =>
                    change.mutate(
                      { host },
                      {
                        onSuccess: () => onRemoved(host),
                      },
                    )
                  }
                >
                  {change.isPending ? (
                    <LoaderCircle aria-hidden="true" className="size-3.5 motion-safe:animate-spin" />
                  ) : (
                    <Trash2 aria-hidden="true" className="size-3.5" />
                  )}
                  Confirm
                </Button>
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  className="h-7 px-2 text-[12px] text-muted hover:text-fg"
                  disabled={change.isPending}
                  onClick={() => {
                    change.reset();
                    setConfirming(false);
                  }}
                >
                  Cancel
                </Button>
              </>
            ) : (
              <Button
                type="button"
                variant="ghost"
                size="sm"
                className="h-7 gap-1.5 px-2 text-[12px] text-muted hover:text-red"
                onClick={() => {
                  change.reset();
                  setConfirming(true);
                }}
              >
                <Trash2 aria-hidden="true" className="size-3.5" />
                Remove
              </Button>
            )}
          </div>
        ) : null}
      </div>

      {confirming ? (
        <p className="m-0 mt-2 pl-10 text-[11.5px] text-muted">
          Apps pulling from <code className="font-mono text-fg-2">{host}</code> will fail until credentials are added
          again.
        </p>
      ) : null}

      {failure ? (
        <p className="m-0 mt-2 pl-10 text-[11.5px] text-red" role="alert">
          {failure}
        </p>
      ) : null}
    </li>
  );
}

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
