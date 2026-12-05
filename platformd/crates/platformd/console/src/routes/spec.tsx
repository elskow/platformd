import { useEffect, useState } from "react";
import { Check, LoaderCircle, RefreshCw, RotateCcw, TriangleAlert } from "lucide-react";

import { ApiError } from "../api/client";
import { useReconcile, useSaveSpec, useSpec } from "../api/hooks";
import { useUnsavedGuard } from "../lib/use-unsaved-guard";
import { Field, Hint } from "@/components/field";
import { Notice } from "@/components/notice";
import { EmptyState, PageActions, PageHead, PageSub } from "@/components/page";
import { EditorCardSkeleton } from "@/components/skeletons";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";

export function SpecPage() {
  const spec = useSpec();
  const save = useSaveSpec();
  const reconcile = useReconcile();
  const [draft, setDraft] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const original = spec.data?.yaml ?? "";
  const text = draft ?? original;
  const dirty = draft !== null && draft !== original;
  const error = save.error instanceof ApiError
    ? save.error
    : reconcile.error instanceof ApiError
      ? reconcile.error
      : null;
  const lines = text === "" ? 0 : text.split("\n").length;

  useUnsavedGuard(dirty);

  const onSave = () => {
    setNotice(null);
    save.mutate(text, {
      onSuccess: () => {
        setDraft(null);
        setNotice("Saved apps.yaml. The daemon is reconciling the fleet.");
      },
    });
  };

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "s") {
        event.preventDefault();
        if (dirty && !save.isPending) {
          onSave();
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  });

  return (
    <>
      <PageHead>
        <div>
          <h1>apps.yaml</h1>
          <PageSub>
            The single desired-state document. Saving validates the whole file before
            replacing it, then reconciles.
          </PageSub>
        </div>
        {spec.data ? (
          <PageActions>
            <Button
              type="button"
              variant="ghost"
              disabled={reconcile.isPending || save.isPending}
              onClick={() => {
                setNotice(null);
                reconcile.mutate(undefined, {
                  onSuccess: (res) =>
                    setNotice(
                      res.routes_error
                        ? `Synced ${res.apps_seen} apps (${res.transitioned} changed), route sync warning: ${res.routes_error}`
                        : `Synced ${res.apps_seen} apps (${res.transitioned} changed).`,
                    ),
                });
              }}
            >
              {reconcile.isPending ? (
                <LoaderCircle aria-hidden="true" className="motion-safe:animate-spin" />
              ) : (
                <RefreshCw aria-hidden="true" />
              )}
              Sync now
            </Button>
            <Button
              type="button"
              variant="ghost"
              disabled={!dirty || save.isPending}
              onClick={() => setDraft(null)}
            >
              <RotateCcw aria-hidden="true" />
              Discard
            </Button>
            <Button
              type="button"
              variant="primary"
              disabled={!dirty || save.isPending}
              onClick={onSave}
            >
              {save.isPending ? (
                <LoaderCircle aria-hidden="true" className="motion-safe:animate-spin" />
              ) : (
                <Check aria-hidden="true" />
              )}
              {save.isPending ? "Saving…" : "Save apps.yaml"}
            </Button>
          </PageActions>
        ) : null}
      </PageHead>

      <div id="toasts" aria-live="polite">
        {notice ? (
          <Notice tone="notice" onDismiss={() => setNotice(null)} className="mb-4">
            {notice}
          </Notice>
        ) : null}
        {error ? (
          <Notice
            tone="error"
            onDismiss={() => {
              save.reset();
              reconcile.reset();
            }}
            className="mb-4"
          >
            {error.message}
          </Notice>
        ) : null}
      </div>

      {spec.isPending ? (
        <EditorCardSkeleton />
      ) : spec.isError ? (
        <EmptyState
          title={(spec.error as ApiError).message}
          icon={<TriangleAlert aria-hidden="true" className="size-6" />}
          hint="Reading apps.yaml needs the operator role."
          action={
            <Button type="button" onClick={() => void spec.refetch()}>
              <RotateCcw aria-hidden="true" />
              Try again
            </Button>
          }
        />
      ) : (
        <Card>
          <CardContent>
            <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
              <code className="truncate text-[12px] text-muted">{spec.data.path}</code>
              <span className="text-[12px] text-muted">
                {lines} {lines === 1 ? "line" : "lines"}
                {dirty ? " · unsaved changes" : ""}
              </span>
            </div>
            <Field wide>
              <Label htmlFor="spec-yaml" className="sr-only">
                apps.yaml contents
              </Label>
              <Textarea
                id="spec-yaml"
                className="resize-y overflow-x-auto whitespace-pre bg-surface-2 font-mono text-[12px] leading-[1.55] focus-visible:outline-accent"
                rows={28}
                spellCheck={false}
                value={text}
                onChange={(event) => setDraft(event.target.value)}
              />
            </Field>
            {dirty ? (
              <Hint className="mt-2">Saving replaces the file atomically after validation. Tip: press Cmd/Ctrl+S to save.</Hint>
            ) : (
              <Hint className="mt-2">Tip: press Cmd/Ctrl+S to save changes when editing.</Hint>
            )}
          </CardContent>
        </Card>
      )}
    </>
  );
}
