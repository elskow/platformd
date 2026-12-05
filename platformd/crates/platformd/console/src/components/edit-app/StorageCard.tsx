import { HardDrive } from "lucide-react";

import type { AppForm } from "@/api/client";
import { StorageBackupFields } from "@/components/app-form/StorageBackupFields";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";

export function StorageCard({
  current,
  fieldErrors,
  dirty,
  patch,
}: {
  current: AppForm;
  fieldErrors: Record<string, string>;
  dirty: boolean;
  patch: (change: Partial<AppForm>) => void;
}) {
  return (
    <Card id="section-storage" className="scroll-mt-6 overflow-hidden !p-0">
      <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-2 border-b border-border px-4 py-3">
        <div className="flex items-center gap-2">
          <HardDrive aria-hidden="true" className="size-4 text-muted" />
          <CardTitle className="text-[13px]">Storage &amp; Backups</CardTitle>
          {dirty ? (
            <span className="inline-flex h-4.5 items-center rounded-full border border-amber-500/30 bg-amber-500/10 px-1.5 text-[10.5px] font-medium text-amber-700 dark:text-amber-300">
              Edited
            </span>
          ) : null}
        </div>
        <span className="inline-flex h-5 items-center rounded-full border border-border bg-surface-2 px-2 font-mono text-[11px] text-muted">
          {current.volumes.length} {current.volumes.length === 1 ? "volume" : "volumes"}
        </span>
      </CardHeader>
      <CardContent className="p-4">
        <StorageBackupFields
          idPrefix="edit"
          volumes={current.volumes}
          backupHour={current.backup_hour}
          backupKeep={current.backup_keep}
          volumeError={fieldErrors.volumes}
          hourError={fieldErrors.backup_hour}
          keepError={fieldErrors.backup_keep}
          onVolumesChange={(volumes) => patch({ volumes })}
          onBackupChange={(change) => patch(change)}
        />
      </CardContent>
    </Card>
  );
}
