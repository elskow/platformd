import { Activity, Cpu, Globe, HardDrive, Layers } from "lucide-react";

import type { AppForm } from "@/api/client";
import { Card, CardHeader } from "@/components/ui/card";
import type { SectionDirty } from "@/lib/app-sections";

export function SectionNavigator({ current, sectionDirty }: { current: AppForm; sectionDirty: SectionDirty }) {
  const isWeb = current.kind === "web";
  const linkCount = current.links
    .split(",")
    .map((entry) => entry.trim())
    .filter(Boolean).length;

  return (
    <Card className="overflow-hidden !p-0">
      <CardHeader className="flex flex-row items-center justify-between border-b border-border px-3.5 py-2.5">
        <span className="text-[12px] font-semibold text-fg">Configuration sections</span>
        <span className="font-mono text-[11px] text-muted">{isWeb ? "5 groups" : "4 groups"}</span>
      </CardHeader>
      <nav aria-label="Configuration sections" className="divide-y divide-border/70">
        {isWeb ? (
          <a
            href="#section-route"
            className="flex items-center justify-between gap-2 px-3.5 py-2.5 text-[12px] transition-colors hover:bg-surface-2/55"
          >
            <span className="flex items-center gap-2 font-medium text-fg-2">
              <Globe aria-hidden="true" className="size-3.5 text-muted" />
              Domain
            </span>
            <span className="font-mono text-[11px] text-muted">public route</span>
          </a>
        ) : null}

        <a
          href="#section-runtime"
          className="flex items-center justify-between gap-2 px-3.5 py-2.5 text-[12px] transition-colors hover:bg-surface-2/55"
        >
          <span className="flex items-center gap-2 font-medium text-fg-2">
            <Cpu aria-hidden="true" className="size-3.5 text-muted" />
            Runtime
          </span>
          <span className="flex items-center gap-1.5 font-mono text-[11px] text-muted">
            {current.mem} · {current.cpu}c
            {sectionDirty.runtime ? <span className="size-1.5 rounded-full bg-amber-500" /> : null}
          </span>
        </a>

        <a
          href="#section-health"
          className="flex items-center justify-between gap-2 px-3.5 py-2.5 text-[12px] transition-colors hover:bg-surface-2/55"
        >
          <span className="flex items-center gap-2 font-medium text-fg-2">
            <Activity aria-hidden="true" className="size-3.5 text-muted" />
            Health &amp; Sleep
          </span>
          <span className="flex items-center gap-1.5 font-mono text-[11px] text-muted">
            {current.health} · {current.idle_timeout || "always on"}
            {sectionDirty.health ? <span className="size-1.5 rounded-full bg-amber-500" /> : null}
          </span>
        </a>

        <a
          href="#section-storage"
          className="flex items-center justify-between gap-2 px-3.5 py-2.5 text-[12px] transition-colors hover:bg-surface-2/55"
        >
          <span className="flex items-center gap-2 font-medium text-fg-2">
            <HardDrive aria-hidden="true" className="size-3.5 text-muted" />
            Storage
          </span>
          <span className="flex items-center gap-1.5 font-mono text-[11px] text-muted">
            {current.volumes.length} vol
            {current.backup_hour !== "" ? ` · ${String(current.backup_hour).padStart(2, "0")}:00` : ""}
            {sectionDirty.storage ? <span className="size-1.5 rounded-full bg-amber-500" /> : null}
          </span>
        </a>

        <a
          href="#section-deps"
          className="flex items-center justify-between gap-2 px-3.5 py-2.5 text-[12px] transition-colors hover:bg-surface-2/55"
        >
          <span className="flex items-center gap-2 font-medium text-fg-2">
            <Layers aria-hidden="true" className="size-3.5 text-muted" />
            Dependencies
          </span>
          <span className="flex items-center gap-1.5 font-mono text-[11px] text-muted">
            {linkCount} {linkCount === 1 ? "link" : "links"}
            {sectionDirty.deps ? <span className="size-1.5 rounded-full bg-amber-500" /> : null}
          </span>
        </a>
      </nav>
    </Card>
  );
}
