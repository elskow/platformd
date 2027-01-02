import { useMemo, useState } from "react";
import { CircleNotch, Stack } from "@phosphor-icons/react";

import { useGroupApps } from "../api/hooks";
import type { AppRow } from "../api/client";

import { MemberRow } from "@/components/apps/member-row";
import { SectionHeader } from "@/components/apps/section-header";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { useToast } from "@/components/ui/toast";
import { errorMessage } from "@/lib/errors";

const DEPLOYMENT_RE = /^[a-z][a-z0-9-]{1,30}[a-z0-9]$/;

export function GroupForm({
  apps,
  canOperate,
  existingDeployments = [],
  onGrouped,
}: {
  apps: AppRow[];
  canOperate: boolean;
  existingDeployments?: string[];
  onGrouped: (message: string) => void;
}) {
  const group = useGroupApps();
  const toast = useToast();

  const [grouping, setGrouping] = useState(false);
  const [selected, setSelected] = useState<string[]>([]);
  const [deployment, setDeployment] = useState("");

  const visibleNames = useMemo(() => new Set(apps.map((app) => app.name)), [apps]);
  const activeSelected = useMemo(
    () => selected.filter((name) => visibleNames.has(name)),
    [selected, visibleNames],
  );
  const allSelected = apps.length > 0 && activeSelected.length === apps.length;
  const validName = DEPLOYMENT_RE.test(deployment);
  const ready = activeSelected.length > 0 && validName;

  const toggleApp = (name: string, checked: boolean) => {
    setSelected((current) =>
      checked
        ? current.includes(name)
          ? current
          : [...current, name]
        : current.filter((item) => item !== name),
    );
  };

  const toggleAll = (checked: boolean) => {
    if (checked) {
      setSelected(apps.map((app) => app.name));
    } else {
      setSelected((current) => current.filter((name) => !visibleNames.has(name)));
    }
  };

  const cancelGrouping = () => {
    setGrouping(false);
    setSelected([]);
    setDeployment("");
  };

  return (
    <div className="flex min-w-0 flex-col gap-3">
      <SectionHeader
        title="Standalone"
        count={apps.length}
        aside={
          canOperate && !grouping ? (
            <Button type="button" variant="ghost" size="sm" onClick={() => setGrouping(true)}>
              <Stack aria-hidden="true" />
              Group into deployment
            </Button>
          ) : null
        }
      />

      <form
        noValidate
        className="min-w-0 overflow-hidden rounded-card border border-border bg-surface"
        onSubmit={(event) => {
          event.preventDefault();
          if (!ready) return;

          group.mutate(
            {
              deployment,
              apps: activeSelected,
            },
            {
              onSuccess: (result) => {
                const noun = result.moved === 1 ? "app" : "apps";
                onGrouped(`Grouped ${result.moved} ${noun} into ${result.deployment}.`);
                cancelGrouping();
              },
              onError: (error) => toast.error(errorMessage(error, "Could not group the selected apps.")),
            },
          );
        }}
      >
        {grouping && canOperate ? (
          <div className="border-b border-border bg-surface-2/35 px-4 py-2.5">
            <div className="flex min-w-0 flex-wrap items-center justify-between gap-2.5">
              <label className="flex min-w-0 cursor-pointer select-none items-center gap-2 text-[12px] text-muted">
                <Checkbox
                  aria-label="Select all standalone apps"
                  checked={allSelected}
                  onCheckedChange={(value) => toggleAll(value === true)}
                />
                <span className="truncate font-medium text-fg-2">
                  {activeSelected.length > 0 ? `${activeSelected.length} selected` : "Select apps"}
                </span>
              </label>

              <div className="flex min-w-0 flex-wrap items-center gap-1.5">
                <Input
                  id="group-name"
                  name="deployment"
                  placeholder="deployment-name"
                  aria-label="Deployment name"
                  spellCheck={false}
                  autoCapitalize="none"
                  autoCorrect="off"
                  autoComplete="off"
                  value={deployment}
                  onChange={(event) => setDeployment(event.target.value.trim().toLowerCase())}
                  className="h-7 w-44 bg-bg font-mono text-[12px]"
                />

                <Button
                  type="submit"
                  variant="primary"
                  size="sm"
                  disabled={!ready || group.isPending}
                >
                  {group.isPending ? (
                    <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
                  ) : null}
                  {activeSelected.length > 0 ? `Move (${activeSelected.length})` : "Move"}
                </Button>

                <Button type="button" variant="ghost" size="sm" onClick={cancelGrouping}>
                  Cancel
                </Button>
              </div>
            </div>

            {existingDeployments.length > 0 ? (
              <div className="mt-2 flex flex-wrap items-center gap-x-2.5 gap-y-1 text-[12px]">
                <span className="text-muted">Existing local:</span>
                {existingDeployments.map((name) => (
                  <button
                    key={name}
                    type="button"
                    onClick={() => setDeployment(name)}
                    className={`cursor-pointer bg-transparent p-0 font-mono text-[12px] transition-colors ${
                      deployment === name
                        ? "font-semibold text-fg underline underline-offset-4"
                        : "text-muted hover:text-fg"
                    }`}
                  >
                    {name}
                  </button>
                ))}
              </div>
            ) : null}

            {deployment.length > 0 && !validName ? (
              <p className="m-0 mt-1.5 text-[12px] text-amber">
                Use 3–32 lowercase letters, numbers, or hyphens, starting with a letter.
              </p>
            ) : null}
          </div>
        ) : null}

        <ul className="m-0 list-none divide-y divide-border p-0">
          {apps.map((app) => (
            <MemberRow
              key={app.name}
              app={app}
              canOperate={canOperate}
              selectable={grouping && canOperate}
              checked={activeSelected.includes(app.name)}
              onToggle={(checked) => toggleApp(app.name, checked)}
            />
          ))}
        </ul>
      </form>
    </div>
  );
}
