import { HardDrive } from "@phosphor-icons/react";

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
    <Card id="section-storage" className="scroll-mt-6 overflow-hidden">
      <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-2 border-b border-border px-4 py-3">
        <div className="flex items-center gap-2">
          <HardDrive aria-hidden="true" className="size-4 text-muted" />
          <CardTitle className="text-[13px]">Storage &amp; Backups</CardTitle>
          {dirty ? (
            <span className="size-1.5 rounded-full bg-amber" aria-label="Edited" />
          ) : null}
        </div>
        <span className="font-mono text-[11.5px] text-faint">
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
