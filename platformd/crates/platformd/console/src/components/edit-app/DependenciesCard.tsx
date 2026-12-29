import { Link } from "@tanstack/react-router";
import { Stack } from "@phosphor-icons/react";

import type { AppForm } from "@/api/client";
import { LinkPicker } from "@/components/app-form/LinkPicker";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";

export function DependenciesCard({
  name,
  current,
  fieldErrors,
  dirty,
  linkCandidates,
  patch,
}: {
  name: string;
  current: AppForm;
  fieldErrors: Record<string, string>;
  dirty: boolean;
  linkCandidates: string[];
  patch: (change: Partial<AppForm>) => void;
}) {
  return (
    <Card id="section-deps" className="scroll-mt-6 overflow-hidden">
      <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-2 border-b border-border px-4 py-3">
        <div className="flex items-center gap-2">
          <Stack aria-hidden="true" className="size-4 text-muted" />
          <CardTitle className="text-[13px]">Dependencies &amp; Environment</CardTitle>
          {dirty ? (
            <span className="inline-flex h-4.5 items-center rounded-full border border-amber-border bg-amber-soft px-1.5 text-[10.5px] font-medium text-amber">
              Edited
            </span>
          ) : null}
        </div>
        <Button variant="link" size="link" asChild className="text-[12px]">
          <Link to="/apps/$name/env" params={{ name }}>
            Manage {name}.env →
          </Link>
        </Button>
      </CardHeader>
      <CardContent className="flex flex-col gap-4 p-4">
        <LinkPicker
          id="edit-links"
          value={current.links}
          candidates={linkCandidates}
          error={fieldErrors.links}
          onChange={(links) => patch({ links })}
        />

        <label
          htmlFor="edit-env-file"
          className="flex cursor-pointer items-center justify-between gap-3 rounded-control border border-border bg-surface-2/40 px-3.5 py-2.5 text-[12.5px] text-fg-2 transition-colors hover:bg-surface-2/70 select-none"
        >
          <div className="flex items-center gap-2.5">
            <Checkbox
              id="edit-env-file"
              checked={current.env_file}
              onCheckedChange={(checked) => patch({ env_file: checked === true })}
            />
            <span>
              Load <code className="font-mono text-fg">{name}.env</code> secrets file on startup
            </span>
          </div>
          <span className="hidden font-mono text-[11px] text-muted sm:inline">
            {current.env_file ? "Enabled" : "Disabled"}
          </span>
        </label>
      </CardContent>
    </Card>
  );
}
