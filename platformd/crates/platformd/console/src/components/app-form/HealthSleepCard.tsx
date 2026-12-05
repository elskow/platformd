import type { AppForm } from "@/api/client";
import { FieldError, Hint } from "@/components/field";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { allowedHealthsForKind } from "@/lib/app-rules";

export function HealthSleepCard({
  current,
  fieldErrors,
  onPatch,
}: {
  current: AppForm;
  fieldErrors: Record<string, string>;
  onPatch: (change: Partial<AppForm>) => void;
}) {
  return (
    <Card>
      <CardHeader>
        <CardTitle>Health &amp; Sleep / Wake</CardTitle>
      </CardHeader>
      <CardContent className="grid grid-cols-4 gap-4 pt-4 [@media(max-width:820px)]:grid-cols-1">
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="edit-health">Health check</Label>
          <Select
            value={current.health}
            disabled={allowedHealthsForKind(current.kind).length === 1}
            onValueChange={(health) => onPatch({ health })}
          >
            <SelectTrigger id="edit-health" className="h-8 w-full bg-bg text-[12.5px]">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {allowedHealthsForKind(current.kind).map((health) => (
                <SelectItem key={health} value={health}>
                  {health}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          {fieldErrors.health ? <FieldError>{fieldErrors.health}</FieldError> : null}
        </div>

        {current.health === "http" ? (
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="edit-health-path">Health path</Label>
            <Input
              id="edit-health-path"
              value={current.health_path}
              spellCheck={false}
              aria-invalid={fieldErrors.health_path ? true : undefined}
              onChange={(event) => onPatch({ health_path: event.target.value })}
              className="h-8 bg-bg font-mono text-[12.5px] aria-[invalid=true]:border-red"
            />
            {fieldErrors.health_path ? <FieldError>{fieldErrors.health_path}</FieldError> : null}
          </div>
        ) : null}

        <div className="flex flex-col gap-1.5">
          <Label htmlFor="edit-idle-timeout">Idle timeout</Label>
          <Input
            id="edit-idle-timeout"
            value={current.idle_timeout}
            spellCheck={false}
            aria-invalid={fieldErrors.idle_timeout ? true : undefined}
            onChange={(event) => onPatch({ idle_timeout: event.target.value })}
            className="h-8 bg-bg font-mono text-[12.5px] aria-[invalid=true]:border-red"
          />
          {fieldErrors.idle_timeout ? (
            <FieldError>{fieldErrors.idle_timeout}</FieldError>
          ) : (
            <Hint>Sleeps after inactivity (60s–24h)</Hint>
          )}
        </div>

        <div className="flex flex-col gap-1.5">
          <Label htmlFor="edit-cold-start">Cold start budget</Label>
          <Input
            id="edit-cold-start"
            value={current.cold_start_budget}
            spellCheck={false}
            aria-invalid={fieldErrors.cold_start_budget ? true : undefined}
            onChange={(event) => onPatch({ cold_start_budget: event.target.value })}
            className="h-8 bg-bg font-mono text-[12.5px] aria-[invalid=true]:border-red"
          />
          {fieldErrors.cold_start_budget ? (
            <FieldError>{fieldErrors.cold_start_budget}</FieldError>
          ) : (
            <Hint>Wake timeout (5s–50s)</Hint>
          )}
        </div>
      </CardContent>
    </Card>
  );
}
