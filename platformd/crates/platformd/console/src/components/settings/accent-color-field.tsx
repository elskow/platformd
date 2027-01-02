import { FieldError } from "@/components/field";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { cn } from "@/lib/utils";

const ACCENT_PRESETS = [
  { label: "Cobalt", hex: "#2563eb" },
  { label: "Indigo", hex: "#4f46e5" },
  { label: "Emerald", hex: "#059669" },
  { label: "Teal", hex: "#0d9488" },
  { label: "Amber", hex: "#d97706" },
  { label: "Tangerine", hex: "#ea580c" },
  { label: "Rose", hex: "#e11d48" },
] as const;

export function AccentColorField({
  value,
  error,
  disabled,
  readOnly,
  pending,
  onChange,
}: {
  value: string | null;
  error?: string;
  disabled: boolean;
  readOnly: boolean;
  pending: boolean;
  onChange: (next: string | null) => void;
}) {
  const normalized = value?.trim().toLowerCase() ?? "";
  const swatchValue = value && /^#[0-9a-f]{6}$/i.test(value) ? value : "#2563eb";

  return (
    <div className="flex flex-col gap-2">
      <Label htmlFor="branding-accent">Accent color</Label>

      <div className="flex flex-wrap items-center gap-2" role="group" aria-label="Preset accent colors">
        {ACCENT_PRESETS.map((preset) => {
          const active = normalized === preset.hex;
          return (
            <button
              key={preset.hex}
              type="button"
              disabled={disabled}
              aria-label={`${preset.label} (${preset.hex})`}
              aria-pressed={active}
              onClick={() => onChange(preset.hex)}
              style={{ backgroundColor: preset.hex }}
              className={cn(
                "size-6 cursor-pointer rounded-full border border-white/15 transition-transform hover:scale-105 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-fg disabled:cursor-not-allowed disabled:opacity-45 [@media(max-width:820px)]:size-9",
                active && "ring-2 ring-fg ring-offset-2 ring-offset-surface",
              )}
            />
          );
        })}

        <Button
          type="button"
          size="xs"
          variant={normalized === "" ? "default" : "ghost"}
          disabled={disabled}
          onClick={() => onChange(null)}
        >
          Default
        </Button>
      </div>

      <div className="flex items-center gap-2">
        <input
          type="color"
          aria-label="Pick custom accent color"
          disabled={disabled}
          value={swatchValue}
          onChange={(e) => onChange(e.target.value)}
          className="h-8 w-10 shrink-0 cursor-pointer rounded-control border border-border-strong bg-surface p-0.5 disabled:cursor-not-allowed disabled:opacity-45 [@media(max-width:820px)]:h-11 [@media(max-width:820px)]:w-11"
        />
        <Input
          id="branding-accent"
          value={value ?? ""}
          disabled={pending}
          readOnly={readOnly}
          aria-readonly={readOnly || undefined}
          aria-describedby={error ? "branding-accent-err" : undefined}
          spellCheck={false}
          autoCapitalize="none"
          autoCorrect="off"
          placeholder="#2563eb (blank = default)"
          className="font-mono text-[12px]"
          onChange={(e) => {
            if (!readOnly) onChange(e.target.value || null);
          }}
        />
      </div>

      {error ? <FieldError id="branding-accent-err">{error}</FieldError> : null}
    </div>
  );
}
