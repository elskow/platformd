import { Link } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { Check, LoaderCircle, SlidersHorizontal, Trash2 } from "lucide-react";

import { ApiError } from "../api/client";
import { useDeleteApp, useEnv, useSaveEnv, useSession } from "../api/hooks";
import { useUnsavedGuard } from "../lib/use-unsaved-guard";
import { Field, FieldError, Hint } from "@/components/field";
import { Notice } from "@/components/notice";
import { PageActions, PageHead, PageSub } from "@/components/page";
import { EditorCardSkeleton } from "@/components/skeletons";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Textarea } from "@/components/ui/textarea";

export function EnvPage({ name }: { name: string }) {
  const session = useSession();
  const env = useEnv(name);
  const save = useSaveEnv();
  const [draft, setDraft] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const text = draft ?? env.data?.content ?? "";
  const dirty = draft !== null && draft !== (env.data?.content ?? "");
  const error = save.error instanceof ApiError ? save.error : null;
  const canOperate = session.data?.can_operate ?? false;

  useUnsavedGuard(dirty);

  const onSave = () => {
    save.mutate(
      { name, content: text },
      {
        onSuccess: () => {
          setDraft(null);
          setNotice(`Saved the secrets file for ${name}.`);
        },
      },
    );
  };

  useEffect(() => {
    if (!canOperate) return;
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
      <nav aria-label="Breadcrumb" className="mb-3 flex items-center gap-1.5 text-[12px] text-muted">
        <Link to="/apps" className="text-muted no-underline hover:text-fg hover:underline">
          Apps
        </Link>
        <span aria-hidden="true">/</span>
        <Link to="/apps/$name" params={{ name }} className="font-mono text-muted no-underline hover:text-fg hover:underline">
          {name}
        </Link>
        <span aria-hidden="true">/</span>
        <span className="text-fg">Secrets</span>
      </nav>

      <PageHead>
        <div>
          <h1>Secrets</h1>
          <PageSub>
            Environment variables for <code>{name}</code>. Written to disk before the next
            reconcile.
          </PageSub>
        </div>
        {canOperate ? (
          <PageActions>
            <Button asChild>
              <Link to="/apps/$name/edit" params={{ name }}>
                <SlidersHorizontal aria-hidden="true" />
                Configure
              </Link>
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
              {save.isPending ? "Saving…" : "Save secrets"}
            </Button>
          </PageActions>
        ) : (
          <Hint>Read-only: saving needs the operator role.</Hint>
        )}
      </PageHead>

      <div id="toasts" aria-live="polite">
        {notice ? (
          <Notice tone="notice" onDismiss={() => setNotice(null)} className="mb-4">
            {notice}
          </Notice>
        ) : null}
        {error ? (
          <Notice tone="error" onDismiss={() => save.reset()} className="mb-4">
            {error.message}
          </Notice>
        ) : null}
      </div>

      {env.isPending ? (
        <EditorCardSkeleton />
      ) : env.isError ? (
        <FieldError>{(env.error as ApiError).message}</FieldError>
      ) : (
        <Card>
          <CardContent>
            <Field wide>
              <Label htmlFor="env-content">KEY=value, one per line</Label>
              <Textarea
                id="env-content"
                className="resize-y overflow-x-auto whitespace-pre bg-surface-2 font-mono text-[12px] leading-[1.55] focus-visible:outline-accent"
                rows={16}
                spellCheck={false}
                placeholder={"DATABASE_URL=postgres://...\n# Lines starting with # are ignored"}
                value={text}
                disabled={!canOperate}
                onChange={(event) => setDraft(event.target.value)}
              />
              <Hint>KEY=value lines; # comments allowed. Press Cmd/Ctrl+S to save.</Hint>
            </Field>
            {dirty ? <Hint className="mt-2">Unsaved changes.</Hint> : null}
          </CardContent>
        </Card>
      )}
    </>
  );
}

export function DeleteAppDialog({
  name,
  onClose,
  onDeleted,
}: {
  name: string;
  onClose: () => void;
  onDeleted: () => void;
}) {
  const remove = useDeleteApp();
  const [typed, setTyped] = useState("");
  const [error, setError] = useState<string | null>(null);
  const busy = remove.isPending;
  const matches = typed === name;

  const confirm = (event: { preventDefault: () => void }) => {
    if (!matches || busy) {
      event.preventDefault();
      return;
    }
    setError(null);
    remove.mutate(name, {
      onSuccess: onDeleted,
      onError: (reason) => {
        setError(reason instanceof ApiError ? reason.message : "The delete failed.");
      },
    });
  };

  return (
    <AlertDialog
      open
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>Delete {name}?</AlertDialogTitle>
          <AlertDialogDescription>
            This stops {name}, removes its units and routes, and updates apps.yaml.
            Secrets stay on disk.
          </AlertDialogDescription>
        </AlertDialogHeader>
        <Field wide className="mt-3">
          <Label htmlFor="delete-confirm">
            Type <code>{name}</code> to confirm
          </Label>
          <Input
            id="delete-confirm"
            autoFocus
            value={typed}
            onChange={(event) => setTyped(event.target.value)}
            spellCheck={false}
            autoComplete="off"
          />
        </Field>
        {error ? <FieldError className="mt-2">{error}</FieldError> : null}
        <AlertDialogFooter>
          <AlertDialogCancel disabled={busy}>Cancel</AlertDialogCancel>
          <AlertDialogAction disabled={!matches || busy} onClick={confirm}>
            {busy ? (
              <LoaderCircle aria-hidden="true" className="motion-safe:animate-spin" />
            ) : (
              <Trash2 aria-hidden="true" />
            )}
            {busy ? "Deleting…" : "Delete app"}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
