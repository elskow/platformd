import { ArrowLeft, ArrowRight, ArrowSquareOut, ArrowsClockwise, CheckCircle, CircleNotch, GitBranch } from "@phosphor-icons/react";

import { FieldError, Hint } from "@/components/field";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardFooter, CardHeader, CardTitle } from "@/components/ui/card";

export function StepInstall({
  slug,
  installUrl,
  fetching,
  error,
  accounts,
  onRefresh,
  onNext,
  onBack,
}: {
  slug: string;
  installUrl: string | null;
  fetching: boolean;
  error: string | null;
  accounts: string[];
  onRefresh: () => void;
  onNext: () => void;
  onBack: () => void;
}) {
  return (
    <Card className="overflow-hidden">
      <CardHeader>
        <div className="flex items-center gap-2">
          <GitBranch aria-hidden="true" className="size-4 text-muted" />
          <CardTitle>Step 3 of 4 - Install App on GitHub</CardTitle>
        </div>
        <Button type="button" variant="default" size="xs" disabled={fetching} onClick={onRefresh}>
          <ArrowsClockwise
            aria-hidden="true"
            className={`text-muted ${fetching ? "motion-safe:animate-spin" : ""}`}
          />
          <span>Refresh</span>
        </Button>
      </CardHeader>
      <CardContent className="flex flex-col gap-4 p-4">
          <div className="rounded-control border border-border bg-surface-2/30 p-4">
            <h2 className="m-0 text-[14px] font-semibold text-fg">Grant repository access</h2>
            <p className="m-0 mt-1 text-[13px] leading-relaxed text-fg-2">
              Open GitHub and install <code className="font-mono text-fg">{slug || "your app"}</code> on the user
              account or organization that owns your repositories. If you enabled{" "}
              <strong className="font-medium text-fg">Redirect on update</strong>, GitHub will return you here
              automatically.
            </p>

            <div className="mt-3.5 flex flex-wrap items-center gap-2.5">
              {installUrl ? (
                <Button variant="primary" size="sm" asChild>
                  <a href={installUrl} target="_blank" rel="noreferrer">
                    <ArrowSquareOut aria-hidden="true" />
                    Install on GitHub
                  </a>
                </Button>
              ) : null}

              <Button type="button" variant="default" size="sm" disabled={fetching} onClick={onRefresh}>
                {fetching ? (
                  <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
                ) : (
                  <ArrowsClockwise aria-hidden="true" />
                )}
                I&apos;ve installed it, check now
              </Button>
            </div>
          </div>

          {error ? (
            <FieldError>{error}</FieldError>
          ) : accounts.length > 0 ? (
            <div className="flex flex-wrap items-center justify-between gap-3 rounded-control border border-green-border bg-green-soft px-4 py-3">
              <div className="flex items-center gap-2.5 text-[13px] text-fg">
                <CheckCircle aria-hidden="true" className="size-4 shrink-0 text-green" />
                <span>
                  Found <strong>{accounts.length}</strong> {accounts.length === 1 ? "installation" : "installations"} (
                  {accounts.join(", ")}).
                </span>
              </div>
              <Button type="button" variant="primary" size="sm" onClick={onNext}>
                Select account
                <ArrowRight aria-hidden="true" />
              </Button>
            </div>
          ) : (
            <Hint>
              No installations detected yet. Once you finish installing on GitHub, click Refresh or continue to the next
              step.
            </Hint>
          )}
      </CardContent>

      <CardFooter>
        <Button type="button" variant="ghost" size="sm" onClick={onBack}>
          <ArrowLeft aria-hidden="true" />
          Back to credentials
        </Button>

        <Button
          type="button"
          variant={accounts.length > 0 ? "primary" : "default"}
          size="sm"
          disabled={accounts.length === 0}
          onClick={onNext}
        >
          Next: Choose account
          <ArrowRight aria-hidden="true" />
        </Button>
      </CardFooter>
    </Card>
  );
}
