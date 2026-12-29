import { Plus, Trash } from "@phosphor-icons/react";

import type { VolumeForm } from "@/api/client";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";

export function StorageBackupFields({
  idPrefix,
  volumes,
  backupHour,
  backupKeep,
  volumeError,
  hourError,
  keepError,
  onVolumesChange,
  onBackupChange,
}: {
  idPrefix: string;
  volumes: VolumeForm[];
  backupHour: string;
  backupKeep: string;
  volumeError?: string;
  hourError?: string;
  keepError?: string;
  onVolumesChange: (volumes: VolumeForm[]) => void;
  onBackupChange: (patch: { backup_hour?: string; backup_keep?: string }) => void;
}) {
  const hasBackup = backupHour.trim() !== "" || backupKeep.trim() !== "";

  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-col gap-2.5">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <span className="block text-[12px] font-medium text-fg-2">Persistent volumes</span>
            <span className="block text-[12px] text-muted">
              Named host storage mounted into the container (backed up when scheduled).
            </span>
          </div>
          <Button
            type="button"
            variant="default"
            size="sm"
            onClick={() => onVolumesChange([...volumes, { name: "", path: "" }])}
          >
            <Plus aria-hidden="true" />
            Add volume
          </Button>
        </div>

        {volumes.length === 0 ? (
          <p className="m-0 rounded-control border border-dashed border-border px-3 py-2 text-[12px] text-muted">
            No persistent volumes attached.
          </p>
        ) : (
          <div className="flex flex-col gap-2">
            {volumes.map((volume, index) => (
              <div
                key={index}
                className="grid grid-cols-[minmax(0,1fr)_minmax(0,1.6fr)_auto] items-center gap-2 [@media(max-width:720px)]:grid-cols-1"
              >
                <Input
                  aria-label={`Volume ${index + 1} name`}
                  placeholder="pgdata"
                  value={volume.name}
                  spellCheck={false}
                  autoComplete="off"
                  onChange={(event) =>
                    onVolumesChange(
                      volumes.map((v, at) => (at === index ? { ...v, name: event.target.value } : v)),
                    )
                  }
                  className="h-8 bg-bg font-mono text-[12.5px]"
                />
                <Input
                  aria-label={`Volume ${index + 1} mount path`}
                  placeholder="/var/lib/postgresql/data"
                  value={volume.path}
                  spellCheck={false}
                  autoComplete="off"
                  onChange={(event) =>
                    onVolumesChange(
                      volumes.map((v, at) => (at === index ? { ...v, path: event.target.value } : v)),
                    )
                  }
                  className="h-8 bg-bg font-mono text-[12.5px]"
                />
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  aria-label={`Remove volume ${volume.name || index + 1}`}
                  className="text-muted hover:text-red"
                  onClick={() => onVolumesChange(volumes.filter((_, at) => at !== index))}
                >
                  <Trash aria-hidden="true" className="size-4" />
                </Button>
              </div>
            ))}
          </div>
        )}

        {volumeError ? (
          <p className="m-0 text-[12px] text-red" role="alert">
            {volumeError}
          </p>
        ) : null}
      </div>

      <div id="backups" className="flex scroll-mt-16 flex-col gap-3 border-t border-border/60 pt-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <span className="block text-[12px] font-medium text-fg-2">Automatic daily backups</span>
            <span className="block text-[12px] text-muted">
              Archive attached volumes once per day and prune older snapshots automatically.
            </span>
          </div>
          <div className="flex items-center gap-2">
            {!hasBackup ? (
              <Button
                type="button"
                variant="default"
                size="sm"
                onClick={() => onBackupChange({ backup_hour: "3", backup_keep: "7" })}
              >
                Enable daily (03:00, keep 7)
              </Button>
            ) : (
              <Button
                type="button"
                variant="ghost"
                size="sm"
                className="border border-border text-muted hover:text-fg"
                onClick={() => onBackupChange({ backup_hour: "", backup_keep: "" })}
              >
                Disable schedule
              </Button>
            )}
          </div>
        </div>

        <div className="grid grid-cols-2 gap-4 [@media(max-width:720px)]:grid-cols-1">
          <div className="flex flex-col gap-1.5">
            <Label htmlFor={`${idPrefix}-backup-hour`} className="text-[12px] font-medium text-fg-2">
              Hour (0–23 UTC)
            </Label>
            <Input
              id={`${idPrefix}-backup-hour`}
              inputMode="numeric"
              placeholder="3"
              value={backupHour}
              aria-invalid={hourError ? true : undefined}
              onChange={(event) => onBackupChange({ backup_hour: event.target.value })}
              className="h-8 bg-bg font-mono text-[12.5px] tabular-nums aria-[invalid=true]:border-red"
            />
            {hourError ? (
              <p className="m-0 text-[12px] text-red" role="alert">
                {hourError}
              </p>
            ) : null}
          </div>

          <div className="flex flex-col gap-1.5">
            <Label htmlFor={`${idPrefix}-backup-keep`} className="text-[12px] font-medium text-fg-2">
              Retain archives
            </Label>
            <Input
              id={`${idPrefix}-backup-keep`}
              inputMode="numeric"
              placeholder="7"
              value={backupKeep}
              aria-invalid={keepError ? true : undefined}
              onChange={(event) => onBackupChange({ backup_keep: event.target.value })}
              className="h-8 bg-bg font-mono text-[12.5px] tabular-nums aria-[invalid=true]:border-red"
            />
            {keepError ? (
              <p className="m-0 text-[12px] text-red" role="alert">
                {keepError}
              </p>
            ) : null}
          </div>
        </div>
      </div>
    </div>
  );
}
