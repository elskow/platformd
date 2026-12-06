import { useState } from "react";
import { ChevronDown, ChevronRight } from "lucide-react";

import type { MemberForm, MemberPatch } from "@/routes/member-form";
import { LinkPicker } from "@/components/app-form/LinkPicker";
import { StorageBackupFields } from "@/components/app-form/StorageBackupFields";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";

export function MemberDisclosures({
  member,
  index,
  linkCandidates,
  errors,
  onChange,
}: {
  member: MemberForm;
  index: number;
  linkCandidates: string[];
  errors: Record<string, string>;
  onChange: (patch: MemberPatch) => void;
}) {
  const [secretsOpen, setSecretsOpen] = useState(false);
  const [storageOpen, setStorageOpen] = useState(false);
  const [advancedOpen, setAdvancedOpen] = useState(false);

  const hasStorageError = Boolean(errors.volumes || errors.backup_hour || errors.backup_keep);
  const hasAdvancedError = Boolean(errors.cpu || errors.idle_timeout || errors.cold_start_budget || errors.links);

  return (
    <div className="flex flex-col divide-y divide-border rounded-control border border-border bg-surface-2/20">
      <div>
        <button
          type="button"
          aria-expanded={secretsOpen}
          onClick={() => setSecretsOpen((open) => !open)}
          className="flex w-full cursor-pointer items-center justify-between px-3 py-2 text-left text-[12.5px] font-medium text-fg-2 hover:text-fg"
        >
          <span>Environment secrets {member.env_text.trim() ? "(configured)" : "(optional)"}</span>
          {secretsOpen ? <ChevronDown className="size-4" /> : <ChevronRight className="size-4" />}
        </button>
        {secretsOpen ? (
          <div className="border-t border-border p-3">
            <Label htmlFor={`member-${index}-env`} className="mb-1.5 block text-[12px] text-muted">
              KEY=value, one per line
            </Label>
            <Textarea
              id={`member-${index}-env`}
              rows={4}
              spellCheck={false}
              placeholder={"DATABASE_URL=postgres://shop-db:5432/app\nPORT=8080"}
              value={member.env_text}
              onChange={(event) => onChange({ env_text: event.target.value })}
              className="bg-bg font-mono text-[12px]"
            />
          </div>
        ) : null}
      </div>

      <div>
        <button
          type="button"
          aria-expanded={storageOpen || hasStorageError}
          onClick={() => setStorageOpen((open) => !open)}
          className="flex w-full cursor-pointer items-center justify-between px-3 py-2 text-left text-[12.5px] font-medium text-fg-2 hover:text-fg"
        >
          <span>
            Storage &amp; backups{" "}
            {member.volumes.length > 0 || member.backup_hour ? "(configured)" : "(optional)"}
          </span>
          {storageOpen || hasStorageError ? <ChevronDown className="size-4" /> : <ChevronRight className="size-4" />}
        </button>
        {storageOpen || hasStorageError ? (
          <div className="border-t border-border p-3">
            <StorageBackupFields
              idPrefix={`member-${index}`}
              volumes={member.volumes}
              backupHour={member.backup_hour}
              backupKeep={member.backup_keep}
              volumeError={errors.volumes}
              hourError={errors.backup_hour}
              keepError={errors.backup_keep}
              onVolumesChange={(volumes) => onChange({ volumes })}
              onBackupChange={(patch) => onChange(patch)}
            />
          </div>
        ) : null}
      </div>

      <div>
        <button
          type="button"
          aria-expanded={advancedOpen || hasAdvancedError}
          onClick={() => setAdvancedOpen((open) => !open)}
          className="flex w-full cursor-pointer items-center justify-between px-3 py-2 text-left text-[12.5px] font-medium text-fg-2 hover:text-fg"
        >
          <span>Resources, sleep timers &amp; links (optional)</span>
          {advancedOpen || hasAdvancedError ? <ChevronDown className="size-4" /> : <ChevronRight className="size-4" />}
        </button>
        {advancedOpen || hasAdvancedError ? (
          <div className="grid grid-cols-3 gap-4 border-t border-border p-3 [@media(max-width:820px)]:grid-cols-1">
            <div className="flex flex-col gap-1.5">
              <Label htmlFor={`member-${index}-cpu`} className="text-[12px] font-medium text-fg-2">
                CPU cores
              </Label>
              <Input
                id={`member-${index}-cpu`}
                value={member.cpu}
                placeholder="0.25"
                aria-invalid={errors.cpu ? true : undefined}
                onChange={(event) => onChange({ cpu: event.target.value })}
                className="h-8 bg-bg font-mono text-[12.5px] aria-[invalid=true]:border-red"
              />
              {errors.cpu ? <p className="m-0 text-[12px] text-red">{errors.cpu}</p> : null}
            </div>

            <div className="flex flex-col gap-1.5">
              <Label htmlFor={`member-${index}-idle`} className="text-[12px] font-medium text-fg-2">
                Idle timeout
              </Label>
              <Input
                id={`member-${index}-idle`}
                value={member.idle_timeout}
                placeholder="10m"
                aria-invalid={errors.idle_timeout ? true : undefined}
                onChange={(event) => onChange({ idle_timeout: event.target.value })}
                className="h-8 bg-bg font-mono text-[12.5px] aria-[invalid=true]:border-red"
              />
              {errors.idle_timeout ? <p className="m-0 text-[12px] text-red">{errors.idle_timeout}</p> : null}
            </div>

            <div className="flex flex-col gap-1.5">
              <Label htmlFor={`member-${index}-cold`} className="text-[12px] font-medium text-fg-2">
                Cold start budget
              </Label>
              <Input
                id={`member-${index}-cold`}
                value={member.cold_start_budget}
                placeholder="15s"
                aria-invalid={errors.cold_start_budget ? true : undefined}
                onChange={(event) => onChange({ cold_start_budget: event.target.value })}
                className="h-8 bg-bg font-mono text-[12.5px] aria-[invalid=true]:border-red"
              />
              {errors.cold_start_budget ? <p className="m-0 text-[12px] text-red">{errors.cold_start_budget}</p> : null}
            </div>

            <LinkPicker
              id={`member-${index}-links`}
              value={member.links}
              candidates={linkCandidates}
              error={errors.links}
              onChange={(links) => onChange({ links })}
            />
          </div>
        ) : null}
      </div>
    </div>
  );
}
