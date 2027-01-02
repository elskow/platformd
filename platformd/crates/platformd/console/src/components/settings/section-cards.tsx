import { Globe, ShieldCheck } from "@phosphor-icons/react";
import { useEffect, useState, type ReactNode } from "react";

import type { RuntimeSettings } from "@/api/settings";
import { Card, CardContent, CardHeader } from "@/components/ui/card";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { FieldError } from "@/components/field";
import { cn } from "@/lib/utils";

export function formatDuration(secs: number): string {
  if (!Number.isFinite(secs) || secs <= 0) return "";
  if (secs % 86_400 === 0) return `${secs / 86_400}d`;
  if (secs % 3_600 === 0) return `${secs / 3_600}h`;
  if (secs >= 3_600) return `${(secs / 3_600).toFixed(1)}h`;
  if (secs % 60 === 0) return `${secs / 60}m`;
  if (secs >= 60) return `${Math.floor(secs / 60)}m ${secs % 60}s`;
  return `${secs}s`;
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "";
  if (bytes >= 1_048_576) return `${(bytes / 1_048_576).toFixed(1)} MiB`;
  if (bytes >= 1_024) return `${Math.round(bytes / 1_024)} KiB`;
  return `${bytes} B`;
}

export function SectionCard({
  id,
  icon,
  title,
  dirty = false,
  badge,
  children,
}: {
  id: string;
  icon: ReactNode;
  title: string;
  dirty?: boolean;
  badge?: ReactNode;
  children: ReactNode;
}) {
  return (
    <Card id={id} className="scroll-mt-6 overflow-hidden">
      <CardHeader>
        <div className="flex items-center gap-2">
          {icon}
          <h2 className="m-0 text-[14px] font-semibold tracking-[-0.015em] text-fg">{title}</h2>
          {dirty ? (
            <span className="size-1.5 rounded-full bg-amber" aria-label="Unsaved changes in section" />
          ) : null}
        </div>
        {badge}
      </CardHeader>
      <CardContent className="flex flex-col gap-4 p-4">{children}</CardContent>
    </Card>
  );
}

export function NumberField({
  id,
  label,
  value,
  hint,
  error,
  disabled,
  readOnly = false,
  min,
  max,
  formatted,
  onChange,
}: {
  id: string;
  label: string;
  value: number;
  hint: string;
  error?: string;
  disabled: boolean;
  readOnly?: boolean;
  min?: number;
  max?: number;
  formatted?: string;
  onChange: (value: number) => void;
}) {
  const [text, setText] = useState(() => (Number.isFinite(value) ? String(value) : ""));
  const [focused, setFocused] = useState(false);
  const descId = `${id}-desc`;

  useEffect(() => {
    if (!focused) {
      setText(Number.isFinite(value) ? String(value) : "");
    }
  }, [value, focused]);

  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex min-h-4 items-center justify-between gap-2">
        <Label htmlFor={id}>{label}</Label>
        {formatted ? (
          <span className="font-mono text-[11px] leading-none tabular-nums text-muted">{formatted}</span>
        ) : null}
      </div>
      <Input
        id={id}
        type="number"
        min={min}
        max={max}
        disabled={disabled}
        readOnly={readOnly}
        aria-readonly={readOnly || undefined}
        aria-describedby={descId}
        value={text}
        aria-invalid={error ? true : undefined}
        className="font-mono tabular-nums"
        onFocus={() => setFocused(true)}
        onBlur={() => {
          setFocused(false);
          if (text.trim() === "") {
            setText(Number.isFinite(value) ? String(value) : "");
          }
        }}
        onChange={(event) => {
          if (readOnly) return;
          const raw = event.target.value;
          setText(raw);
          if (raw.trim() === "") return;
          const parsed = Number(raw);
          if (Number.isFinite(parsed)) {
            onChange(Math.trunc(parsed));
          }
        }}
      />
      {error ? (
        <FieldError id={descId}>{error}</FieldError>
      ) : (
        <p id={descId} className="m-0 text-[12px] text-faint">
          {hint}
        </p>
      )}
    </div>
  );
}

export function ToggleRow({
  id,
  checked,
  disabled,
  label,
  hint,
  onChange,
}: {
  id: string;
  checked: boolean;
  disabled: boolean;
  label: string;
  hint: string;
  onChange: (checked: boolean) => void;
}) {
  return (
    <div className="flex items-start gap-2.5">
      <Checkbox
        id={id}
        checked={checked}
        disabled={disabled}
        className="mt-0.5"
        onCheckedChange={(value) => onChange(value === true)}
      />
      <div className="min-w-0">
        <Label htmlFor={id} className="cursor-pointer font-medium text-fg">
          {label}
        </Label>
        <p className="m-0 mt-0.5 text-[12px] leading-relaxed text-faint">{hint}</p>
      </div>
    </div>
  );
}

export interface SectionProps {
  draft: RuntimeSettings;
  errors: Record<string, string>;
  disabled: boolean;
  readOnly?: boolean;
  pending?: boolean;
  dirty?: boolean;
  update: (fn: (prev: RuntimeSettings) => RuntimeSettings) => void;
}

export function DomainSection({
  draft,
  errors,
  readOnly = false,
  pending = false,
  dirty,
  update,
}: SectionProps) {
  const cleanSuffix = draft.dns.suffix.trim().replace(/^\.+|\.+$/g, "");
  const cleanPublicUrl = draft.api.public_url?.trim().replace(/\/+$/, "") || "";
  return (
    <SectionCard
      id="settings-domain"
      dirty={dirty}
      icon={<Globe aria-hidden="true" className="size-4 text-muted" />}
      title="Domain & Public URL"
    >
      <div className="grid grid-cols-1 gap-x-5 gap-y-4 sm:grid-cols-2">
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="settings-dns-suffix">DNS suffix</Label>
          <Input
            id="settings-dns-suffix"
            disabled={pending}
            readOnly={readOnly}
            aria-readonly={readOnly || undefined}
            aria-describedby="settings-dns-suffix-desc"
            spellCheck={false}
            autoCapitalize="none"
            autoCorrect="off"
            value={draft.dns.suffix}
            placeholder="example.com"
            aria-invalid={errors["dns.suffix"] ? true : undefined}
            className="font-mono"
            onChange={(event) => {
              if (readOnly) return;
              const value = event.target.value;
              update((prev) => ({ ...prev, dns: { suffix: value } }));
            }}
          />
          {errors["dns.suffix"] ? (
            <FieldError id="settings-dns-suffix-desc">{errors["dns.suffix"]}</FieldError>
          ) : (
            <p id="settings-dns-suffix-desc" className="m-0 text-[12px] text-faint">
              App route preview:{" "}
              <code className="font-mono text-fg-2">
                {cleanSuffix ? `https://my-app.${cleanSuffix}` : "not configured"}
              </code>
            </p>
          )}
        </div>
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="settings-public-url">Public URL</Label>
          <Input
            id="settings-public-url"
            disabled={pending}
            readOnly={readOnly}
            aria-readonly={readOnly || undefined}
            aria-describedby="settings-public-url-desc"
            spellCheck={false}
            autoCapitalize="none"
            autoCorrect="off"
            value={draft.api.public_url ?? ""}
            placeholder="https://platform.example.com"
            aria-invalid={errors["api.public_url"] ? true : undefined}
            className="font-mono"
            onChange={(event) => {
              if (readOnly) return;
              const value = event.target.value;
              update((prev) => ({
                ...prev,
                api: { ...prev.api, public_url: value === "" ? null : value },
              }));
            }}
          />
          {errors["api.public_url"] ? (
            <FieldError id="settings-public-url-desc">{errors["api.public_url"]}</FieldError>
          ) : (
            <p id="settings-public-url-desc" className="m-0 text-[12px] text-faint">
              Webhook URL:{" "}
              <code className="font-mono text-fg-2">
                {cleanPublicUrl ? `${cleanPublicUrl}/api/github/webhook` : "unset"}
              </code>
            </p>
          )}
        </div>
      </div>
    </SectionCard>
  );
}

const TTL_PRESETS = [
  { label: "1d", secs: 86_400 },
  { label: "7d", secs: 604_800 },
  { label: "30d", secs: 2_592_000 },
];

export function AccessSection({
  draft,
  errors,
  disabled,
  readOnly = false,
  pending = false,
  dirty,
  update,
}: SectionProps) {
  const [ttlText, setTtlText] = useState(() =>
    draft.api.session_ttl_secs === null ? "" : String(draft.api.session_ttl_secs),
  );
  const [ttlFocused, setTtlFocused] = useState(false);

  useEffect(() => {
    if (!ttlFocused) {
      setTtlText(draft.api.session_ttl_secs === null ? "" : String(draft.api.session_ttl_secs));
    }
  }, [draft.api.session_ttl_secs, ttlFocused]);

  const ttlHuman =
    draft.api.session_ttl_secs === null ? "7d default" : formatDuration(draft.api.session_ttl_secs);

  return (
    <SectionCard
      id="settings-access"
      dirty={dirty}
      icon={<ShieldCheck aria-hidden="true" className="size-4 text-muted" />}
      title="Access & Sessions"
    >
      <ToggleRow
        id="settings-allow-registration"
        checked={draft.api.allow_registration}
        disabled={disabled}
        label="Allow self-service registration"
        hint="When disabled, only an owner can create new user accounts from /admin/users."
        onChange={(checked) => update((prev) => ({ ...prev, api: { ...prev.api, allow_registration: checked } }))}
      />
      <div className="flex max-w-md flex-col gap-1.5">
        <div className="flex min-h-4 flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Label htmlFor="settings-session-ttl">Session TTL (seconds)</Label>
            {ttlHuman ? (
              <span className="font-mono text-[11px] leading-none tabular-nums text-muted">{ttlHuman}</span>
            ) : null}
          </div>
          <div className="flex items-center gap-1 text-[12px]">
            {TTL_PRESETS.map((preset) => {
              const active =
                draft.api.session_ttl_secs === preset.secs ||
                (draft.api.session_ttl_secs === null && preset.secs === 604_800);
              return (
                <button
                  key={preset.secs}
                  type="button"
                  disabled={disabled}
                  onClick={() => {
                    setTtlText(String(preset.secs));
                    update((prev) => ({ ...prev, api: { ...prev.api, session_ttl_secs: preset.secs } }));
                  }}
                  className={cn(
                    "inline-flex min-h-6 cursor-pointer items-center rounded-code bg-transparent px-2 py-0.5 font-mono transition-colors hover:bg-surface-2 disabled:pointer-events-none disabled:opacity-40 [@media(max-width:820px)]:min-h-10 [@media(max-width:820px)]:px-2.5",
                    active ? "font-semibold text-fg underline underline-offset-4" : "text-muted hover:text-fg",
                  )}
                >
                  {preset.label}
                </button>
              );
            })}
          </div>
        </div>
        <Input
          id="settings-session-ttl"
          type="number"
          min={300}
          max={31_536_000}
          disabled={pending}
          readOnly={readOnly}
          aria-readonly={readOnly || undefined}
          aria-describedby="settings-session-ttl-desc"
          value={ttlText}
          placeholder="604800 (7 days default)"
          aria-invalid={errors["api.session_ttl_secs"] ? true : undefined}
          className="font-mono tabular-nums"
          onFocus={() => setTtlFocused(true)}
          onBlur={() => setTtlFocused(false)}
          onChange={(event) => {
            if (readOnly) return;
            const raw = event.target.value;
            setTtlText(raw);
            if (raw.trim() === "") {
              update((prev) => ({ ...prev, api: { ...prev.api, session_ttl_secs: null } }));
              return;
            }
            const parsed = Number(raw);
            if (Number.isFinite(parsed)) {
              update((prev) => ({
                ...prev,
                api: { ...prev.api, session_ttl_secs: Math.trunc(parsed) },
              }));
            }
          }}
        />
        {errors["api.session_ttl_secs"] ? (
          <FieldError id="settings-session-ttl-desc">{errors["api.session_ttl_secs"]}</FieldError>
        ) : (
          <p id="settings-session-ttl-desc" className="m-0 text-[12px] text-faint">
            Leave blank for the 7-day default.
          </p>
        )}
      </div>
    </SectionCard>
  );
}
