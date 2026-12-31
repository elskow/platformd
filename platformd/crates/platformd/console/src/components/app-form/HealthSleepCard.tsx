import { Lock, Pulse } from "@phosphor-icons/react";

import type { AppForm } from "@/api/client";
import { FieldError, Hint } from "@/components/field";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { allowedHealthsForKind } from "@/lib/app-rules";

const HEALTH_PATH_PRESETS = ["/healthz", "/health", "/readyz"];
const IDLE_TIMEOUT_PRESETS = ["60s", "300s", "600s", "1800s", "3600s"];
const COLD_START_PRESETS = ["5s", "10s", "15s", "30s", "50s"];

export function HealthSleepCard({
  current,
  fieldErrors,
  dirty = false,
  scaleToZero = true,
  onPatch,
}: {
  current: AppForm;
  fieldErrors: Record<string, string>;
  dirty?: boolean;
  scaleToZero?: boolean;
  onPatch: (change: Partial<AppForm>) => void;
}) {
  const allowedHealths = allowedHealthsForKind(current.kind);
  const healthLocked = allowedHealths.length === 1;
  const isHttp = current.health === "http";
  const isWeb = current.kind === "web";
  const alwaysOn = Boolean(current.always_on);
  const sleepDisabled = !scaleToZero || alwaysOn;

  const probeSummary = isHttp ? `HTTP ${current.health_path || "/"}` : current.health.toUpperCase();

  return (
    <Card className="overflow-hidden">
      <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-2 border-b border-border px-4 py-3">
        <div className="flex items-center gap-2">
          <Pulse aria-hidden="true" className="size-4 text-muted" />
          <CardTitle className="text-[13px]">Health &amp; Sleep / Wake</CardTitle>
          {dirty ? (
            <span className="size-1.5 rounded-full bg-amber" aria-label="Edited" />
          ) : null}
        </div>

        <span className="font-mono text-[11.5px] text-faint">
          {probeSummary}
          {isWeb && alwaysOn
            ? " · always on"
            : !scaleToZero
              ? " · sleep off"
              : current.idle_timeout
                ? ` · ${current.idle_timeout} idle`
                : ""}
        </span>
      </CardHeader>

      <CardContent className="divide-y divide-border p-0">
        {/* Row 1: Readiness Probe */}
        <div className={`grid grid-cols-1 gap-x-5 gap-y-4 p-4 ${isHttp ? "md:grid-cols-2" : ""}`}>
          <div className="flex flex-col gap-1.5">
            <div className="flex items-center justify-between gap-2">
              <Label htmlFor="edit-health">Health check</Label>
              {healthLocked ? (
                <span className="inline-flex items-center gap-1 font-mono text-[11px] text-muted">
                  <Lock aria-hidden="true" className="size-3 text-faint" />
                  Fixed for {current.kind}
                </span>
              ) : null}
            </div>
            <Select value={current.health} disabled={healthLocked} onValueChange={(health) => onPatch({ health })}>
              <SelectTrigger id="edit-health" className="h-8 w-full bg-bg font-mono text-[13px]">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {allowedHealths.map((health) => (
                  <SelectItem key={health} value={health} className="font-mono text-[13px]">
                    {health}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
            {fieldErrors.health ? (
              <FieldError>{fieldErrors.health}</FieldError>
            ) : (
              <Hint>
                {isHttp
                  ? "Polls an HTTP endpoint until it returns 2xx."
                  : current.health === "tcp"
                    ? "Verifies the container accepts TCP connections on its port."
                    : "Skips readiness probing after container startup."}
              </Hint>
            )}
          </div>

          {isHttp ? (
            <div className="flex flex-col gap-1.5">
              <div className="flex items-center justify-between gap-2">
                <Label htmlFor="edit-health-path">Health path</Label>
                <span className="font-mono text-[11px] text-muted">GET 200 OK</span>
              </div>
              <Input
                id="edit-health-path"
                value={current.health_path}
                placeholder="/healthz"
                spellCheck={false}
                aria-invalid={fieldErrors.health_path ? true : undefined}
                onChange={(event) => onPatch({ health_path: event.target.value })}
                className="h-8 bg-bg font-mono text-[13px] aria-[invalid=true]:border-red"
              />
              <div className="flex flex-wrap items-center gap-x-2.5 gap-y-1 pt-0.5">
                {HEALTH_PATH_PRESETS.map((preset) => {
                  const isActive = current.health_path === preset;
                  return (
                    <button
                      key={preset}
                      type="button"
                      onClick={() => onPatch({ health_path: preset })}
                      className={`cursor-pointer bg-transparent p-0 font-mono text-[11.5px] transition-colors ${
                        isActive
                          ? "font-semibold text-fg underline underline-offset-4"
                          : "text-muted hover:text-fg"
                      }`}
                    >
                      {preset}
                    </button>
                  );
                })}
              </div>
              {fieldErrors.health_path ? <FieldError>{fieldErrors.health_path}</FieldError> : null}
            </div>
          ) : null}
        </div>

        {/* Row 2: Scale-to-Zero Sleep & Wake */}
        <div className="flex flex-col gap-4 bg-surface-2/30 p-4">
          {isWeb ? (
            <label className="flex cursor-pointer items-start gap-2.5">
              <Checkbox
                id="edit-always-on"
                checked={alwaysOn}
                onCheckedChange={(checked) => onPatch({ always_on: checked === true })}
                className="mt-0.5"
              />
              <span className="flex flex-col gap-0.5">
                <span className="text-[13px] font-medium text-fg">
                  Always on (disable scale-to-zero)
                </span>
                <span className="text-[12px] text-muted">
                  Auto-start this web app on deploy and boot, and keep it and its linked services
                  running continuously.
                </span>
              </span>
            </label>
          ) : null}

          <div className="grid grid-cols-1 gap-x-5 gap-y-4 md:grid-cols-2">
          <div className={`flex flex-col gap-1.5 ${sleepDisabled ? "opacity-60" : ""}`}>
            <div className="flex items-center justify-between gap-2">
              <Label htmlFor="edit-idle-timeout">Idle timeout</Label>
              <span className="font-mono text-[11px] text-muted">60s – 24h</span>
            </div>
            <Input
              id="edit-idle-timeout"
              value={current.idle_timeout}
              disabled={sleepDisabled}
              spellCheck={false}
              aria-invalid={fieldErrors.idle_timeout ? true : undefined}
              onChange={(event) => onPatch({ idle_timeout: event.target.value })}
              className="h-8 bg-bg font-mono text-[13px] aria-[invalid=true]:border-red"
            />
            <div className="flex flex-wrap items-center gap-x-2.5 gap-y-1 pt-0.5">
              {IDLE_TIMEOUT_PRESETS.map((preset) => {
                const isActive = current.idle_timeout.trim() === preset;
                return (
                  <button
                    key={preset}
                    type="button"
                    disabled={sleepDisabled}
                    onClick={() => onPatch({ idle_timeout: preset })}
                    className={`cursor-pointer bg-transparent p-0 font-mono text-[11.5px] transition-colors disabled:cursor-not-allowed ${
                      isActive
                        ? "font-semibold text-fg underline underline-offset-4"
                        : "text-muted hover:text-fg"
                    }`}
                  >
                    {preset}
                  </button>
                );
              })}
            </div>
            {fieldErrors.idle_timeout ? (
              <FieldError>{fieldErrors.idle_timeout}</FieldError>
            ) : (
              <Hint>
                {alwaysOn
                  ? "Ignored while Always on is enabled."
                  : !scaleToZero
                    ? "Scale to zero is currently turned off globally in Settings."
                    : "Suspends the container after inactivity to free memory."}
              </Hint>
            )}
          </div>

          <div className="flex flex-col gap-1.5">
            <div className="flex items-center justify-between gap-2">
              <Label htmlFor="edit-cold-start">Cold start budget</Label>
              <span className="font-mono text-[11px] text-muted">5s – 50s</span>
            </div>
            <Input
              id="edit-cold-start"
              value={current.cold_start_budget}
              spellCheck={false}
              aria-invalid={fieldErrors.cold_start_budget ? true : undefined}
              onChange={(event) => onPatch({ cold_start_budget: event.target.value })}
              className="h-8 bg-bg font-mono text-[13px] aria-[invalid=true]:border-red"
            />
            <div className="flex flex-wrap items-center gap-x-2.5 gap-y-1 pt-0.5">
              {COLD_START_PRESETS.map((preset) => {
                const isActive = current.cold_start_budget.trim() === preset;
                return (
                  <button
                    key={preset}
                    type="button"
                    onClick={() => onPatch({ cold_start_budget: preset })}
                    className={`cursor-pointer bg-transparent p-0 font-mono text-[11.5px] transition-colors ${
                      isActive
                        ? "font-semibold text-fg underline underline-offset-4"
                        : "text-muted hover:text-fg"
                    }`}
                  >
                    {preset}
                  </button>
                );
              })}
            </div>
            {fieldErrors.cold_start_budget ? (
              <FieldError>{fieldErrors.cold_start_budget}</FieldError>
            ) : (
              <Hint>Max time to wake and pass health checks on incoming traffic.</Hint>
            )}
          </div>
          </div>
        </div>
      </CardContent>
    </Card>
  );
}
