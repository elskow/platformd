import { useRef, useState } from "react";
import { Palette, Trash, UploadSimple } from "@phosphor-icons/react";

import {
  deleteBrandingAsset,
  uploadBrandingAsset,
  type RuntimeSettings,
} from "@/api/settings";
import { FieldError } from "@/components/field";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { useToast } from "@/components/ui/toast";
import { notifyBrandingUpdated, type RootMode } from "@/lib/branding";
import { AccentColorField } from "./accent-color-field";

interface BrandingSectionProps {
  draft: RuntimeSettings;
  errors: Record<string, string>;
  disabled: boolean;
  readOnly?: boolean;
  pending?: boolean;
  dirty: boolean;
  detectedPages: string[];
  update: (fn: (prev: RuntimeSettings) => RuntimeSettings) => void;
  onAssetChanged: (kind: "logo" | "favicon", path: string | null) => void;
}

const ALL_ERROR_PAGES = ["waking.html", "404.html", "500.html"] as const;

export function BrandingSection({
  draft,
  errors,
  disabled,
  readOnly = false,
  pending = false,
  dirty,
  detectedPages,
  update,
  onAssetChanged,
}: BrandingSectionProps) {
  const toast = useToast();
  const logoInputRef = useRef<HTMLInputElement>(null);
  const faviconInputRef = useRef<HTMLInputElement>(null);
  const [uploading, setUploading] = useState<"logo" | "favicon" | null>(null);

  const b = draft.branding;

  const setBranding = (patch: Partial<RuntimeSettings["branding"]>) => {
    update((prev) => ({ ...prev, branding: { ...prev.branding, ...patch } }));
  };

  const handleUpload = async (kind: "logo" | "favicon", file: File | undefined) => {
    if (!file) return;
    setUploading(kind);
    try {
      const result = await uploadBrandingAsset(kind, file);
      notifyBrandingUpdated();
      onAssetChanged(kind, result.path);
      toast.success(`Updated custom ${kind}.`);
    } catch (error) {
      toast.error(error instanceof Error ? error.message : `Could not upload ${kind}.`);
    } finally {
      setUploading(null);
    }
  };

  const handleRemove = async (kind: "logo" | "favicon") => {
    setUploading(kind);
    try {
      await deleteBrandingAsset(kind);
      notifyBrandingUpdated();
      onAssetChanged(kind, null);
      toast.success(`Removed custom ${kind}.`);
    } catch (error) {
      toast.error(error instanceof Error ? error.message : `Could not remove ${kind}.`);
    } finally {
      setUploading(null);
    }
  };

  return (
    <Card className="overflow-hidden">
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2/40 px-4 py-3">
        <div className="flex items-center gap-2">
          <Palette aria-hidden="true" className="size-4 text-muted" />
          <h2 className="m-0 text-[14px] font-semibold text-fg">Branding & White-label</h2>
          {dirty ? <Badge variant="amber">Unsaved</Badge> : null}
        </div>
        <span className="text-[12px] text-faint">Applies to Console, Auth, Landing, and Nginx error pages</span>
      </div>

      <div className="flex flex-col gap-5 p-4 sm:p-5">
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="branding-name">Display name</Label>
            <Input
              id="branding-name"
              value={b.name}
              disabled={pending}
              readOnly={readOnly}
              aria-readonly={readOnly || undefined}
              aria-describedby={errors["branding.name"] ? "branding-name-err" : undefined}
              placeholder="platformd"
              onChange={(e) => {
                if (!readOnly) setBranding({ name: e.target.value });
              }}
            />
            {errors["branding.name"] ? <FieldError id="branding-name-err">{errors["branding.name"]}</FieldError> : null}
          </div>

          <div className="flex flex-col gap-1.5">
            <Label htmlFor="branding-root-mode">Root page (/)</Label>
            <Select
              value={b.root_mode}
              disabled={disabled}
              onValueChange={(value) => setBranding({ root_mode: value as RootMode })}
            >
              <SelectTrigger id="branding-root-mode">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="landing">Built-in landing page</SelectItem>
                <SelectItem value="login">Redirect to sign in</SelectItem>
                <SelectItem value="custom">Custom HTML file or redirect URL</SelectItem>
              </SelectContent>
            </Select>
            {errors["branding.root_mode"] ? <FieldError>{errors["branding.root_mode"]}</FieldError> : null}
          </div>
        </div>

        {b.root_mode === "custom" ? (
          <div className="grid grid-cols-1 gap-4 rounded-control border border-border bg-surface-2/25 p-3.5 sm:grid-cols-2">
            <div className="flex flex-col gap-1.5">
              <Label htmlFor="branding-landing-path">Custom landing HTML path</Label>
              <Input
                id="branding-landing-path"
                value={b.custom_landing_path ?? ""}
                disabled={pending}
                readOnly={readOnly}
                aria-readonly={readOnly || undefined}
                spellCheck={false}
                autoCapitalize="none"
                autoCorrect="off"
                placeholder="/var/lib/platformd/custom/landing.html"
                className="font-mono text-[12px]"
                onChange={(e) => {
                  if (!readOnly) setBranding({ custom_landing_path: e.target.value || null });
                }}
              />
            </div>
            <div className="flex flex-col gap-1.5">
              <Label htmlFor="branding-landing-url">Or redirect URL</Label>
              <Input
                id="branding-landing-url"
                value={b.custom_landing_url ?? ""}
                disabled={pending}
                readOnly={readOnly}
                aria-readonly={readOnly || undefined}
                aria-describedby={errors["branding.custom_landing_url"] ? "branding-landing-url-err" : undefined}
                spellCheck={false}
                autoCapitalize="none"
                autoCorrect="off"
                placeholder="https://example.com"
                onChange={(e) => {
                  if (!readOnly) setBranding({ custom_landing_url: e.target.value || null });
                }}
              />
              {errors["branding.custom_landing_url"] ? (
                <FieldError id="branding-landing-url-err">{errors["branding.custom_landing_url"]}</FieldError>
              ) : null}
            </div>
          </div>
        ) : null}

        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <div className="flex flex-col gap-2 rounded-control border border-border bg-surface-2/20 p-3.5">
            <div className="flex items-center justify-between gap-2">
              <span className="text-[13px] font-medium text-fg">Logo</span>
              <span className="font-mono text-[11px] text-faint">SVG / PNG / WebP · 512 KiB max</span>
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <input
                ref={logoInputRef}
                type="file"
                accept=".svg,.png,.webp,image/svg+xml,image/png,image/webp"
                className="hidden"
                onChange={(e) => {
                  const file = e.target.files?.[0];
                  e.target.value = "";
                  void handleUpload("logo", file);
                }}
              />
              <Button
                type="button"
                size="sm"
                disabled={disabled || uploading !== null}
                onClick={() => logoInputRef.current?.click()}
              >
                <UploadSimple aria-hidden="true" />
                {uploading === "logo" ? "Uploading…" : b.logo_path ? "Replace" : "Upload logo"}
              </Button>
              {b.logo_path ? (
                <Button
                  type="button"
                  size="sm"
                  variant="ghost"
                  disabled={disabled || uploading !== null}
                  onClick={() => void handleRemove("logo")}
                >
                  <Trash aria-hidden="true" />
                  Clear
                </Button>
              ) : null}
            </div>
          </div>

          <div className="flex flex-col gap-2 rounded-control border border-border bg-surface-2/20 p-3.5">
            <div className="flex items-center justify-between gap-2">
              <span className="text-[13px] font-medium text-fg">Favicon</span>
              <span className="font-mono text-[11px] text-faint">ICO / SVG / PNG · 128 KiB max</span>
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <input
                ref={faviconInputRef}
                type="file"
                accept=".ico,.svg,.png,image/x-icon,image/svg+xml,image/png"
                className="hidden"
                onChange={(e) => {
                  const file = e.target.files?.[0];
                  e.target.value = "";
                  void handleUpload("favicon", file);
                }}
              />
              <Button
                type="button"
                size="sm"
                disabled={disabled || uploading !== null}
                onClick={() => faviconInputRef.current?.click()}
              >
                <UploadSimple aria-hidden="true" />
                {uploading === "favicon" ? "Uploading…" : b.favicon_path ? "Replace" : "Upload favicon"}
              </Button>
              {b.favicon_path ? (
                <Button
                  type="button"
                  size="sm"
                  variant="ghost"
                  disabled={disabled || uploading !== null}
                  onClick={() => void handleRemove("favicon")}
                >
                  <Trash aria-hidden="true" />
                  Clear
                </Button>
              ) : null}
            </div>
          </div>
        </div>

        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <AccentColorField
            value={b.accent_color}
            error={errors["branding.accent_color"]}
            disabled={disabled}
            readOnly={readOnly}
            pending={pending}
            onChange={(next) => setBranding({ accent_color: next })}
          />

          <div className="flex flex-col gap-1.5">
            <Label htmlFor="branding-support">Support / repository URL</Label>
            <Input
              id="branding-support"
              value={b.support_url ?? ""}
              disabled={pending}
              readOnly={readOnly}
              aria-readonly={readOnly || undefined}
              aria-describedby={errors["branding.support_url"] ? "branding-support-err" : undefined}
              spellCheck={false}
              autoCapitalize="none"
              autoCorrect="off"
              placeholder="https://example.com/support"
              onChange={(e) => {
                if (!readOnly) setBranding({ support_url: e.target.value || null });
              }}
            />
            {errors["branding.support_url"] ? (
              <FieldError id="branding-support-err">{errors["branding.support_url"]}</FieldError>
            ) : null}
          </div>
        </div>

        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="branding-footer">Footer text</Label>
            <Input
              id="branding-footer"
              value={b.footer_text ?? ""}
              disabled={pending}
              readOnly={readOnly}
              aria-readonly={readOnly || undefined}
              aria-describedby={errors["branding.footer_text"] ? "branding-footer-err" : undefined}
              placeholder="Optional short footer text"
              onChange={(e) => {
                if (!readOnly) setBranding({ footer_text: e.target.value || null });
              }}
            />
            {errors["branding.footer_text"] ? (
              <FieldError id="branding-footer-err">{errors["branding.footer_text"]}</FieldError>
            ) : null}
          </div>

          <div className="flex items-start gap-2.5 self-end pb-1.5">
            <Checkbox
              id="branding-powered-by"
              checked={b.show_powered_by}
              disabled={disabled}
              onCheckedChange={(checked) => setBranding({ show_powered_by: checked === true })}
            />
            <Label htmlFor="branding-powered-by" className="cursor-pointer font-normal text-fg-2">
              Show &ldquo;Powered by platformd&rdquo; in footer
            </Label>
          </div>
        </div>

        <div className="grid grid-cols-1 gap-4 border-t border-border pt-4 sm:grid-cols-2">
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="branding-css">Custom CSS file path</Label>
            <Input
              id="branding-css"
              value={b.custom_css_path ?? ""}
              disabled={pending}
              readOnly={readOnly}
              aria-readonly={readOnly || undefined}
              spellCheck={false}
              autoCapitalize="none"
              autoCorrect="off"
              placeholder="/var/lib/platformd/custom/theme.css"
              className="font-mono text-[12px]"
              onChange={(e) => {
                if (!readOnly) setBranding({ custom_css_path: e.target.value || null });
              }}
            />
          </div>

          <div className="flex flex-col gap-1.5">
            <Label htmlFor="branding-pages-dir">Custom error pages directory</Label>
            <Input
              id="branding-pages-dir"
              value={b.error_pages_dir ?? ""}
              disabled={pending}
              readOnly={readOnly}
              aria-readonly={readOnly || undefined}
              spellCheck={false}
              autoCapitalize="none"
              autoCorrect="off"
              placeholder="/var/lib/platformd/custom/pages"
              className="font-mono text-[12px]"
              onChange={(e) => {
                if (!readOnly) setBranding({ error_pages_dir: e.target.value || null });
              }}
            />
            <div className="flex flex-wrap items-center gap-1.5 pt-0.5">
              {ALL_ERROR_PAGES.map((file) => {
                const active = detectedPages.includes(file);
                return (
                  <Badge key={file} variant={active ? "green" : "neutral"} className="font-mono text-[11px]">
                    {file}
                  </Badge>
                );
              })}
            </div>
          </div>
        </div>
      </div>
    </Card>
  );
}
