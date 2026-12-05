import { lazy, Suspense, useEffect, useMemo, useRef, useState } from "react";
import { Check, LoaderCircle, RefreshCw, RotateCcw, TriangleAlert } from "lucide-react";

import { ApiError } from "../api/client";
import { useReconcile, useSaveSpec, useSpec } from "../api/hooks";
import { useUnsavedGuard } from "../lib/use-unsaved-guard";
import { Notice } from "@/components/notice";
import { EmptyState, PageActions, PageHead, PageSub } from "@/components/page";
import { EditorCardSkeleton } from "@/components/skeletons";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { DefinedApps, type ParsedAppEntry } from "@/components/spec/defined-apps";
import { DesiredStateHeader } from "@/components/spec/desired-state-header";
import type { YamlEditorHandle } from "@/components/spec/yaml-editor";

const YamlEditor = lazy(() =>
  import("@/components/spec/yaml-editor").then((module) => ({ default: module.YamlEditor })),
);

function parseAppEntries(yaml: string): ParsedAppEntry[] {
  const entries: ParsedAppEntry[] = [];
  const lines = yaml.split("\n");
  let inApps = false;
  let appIndent: number | null = null;

  for (const [index, rawLine] of lines.entries()) {
    const trimmed = rawLine.trim();
    if (!trimmed || trimmed.startsWith("#")) continue;

    const indent = rawLine.search(/\S/);
    if (indent === 0) {
      inApps = /^apps:\s*(#.*)?$/.test(trimmed);
      appIndent = null;
      continue;
    }

    if (!inApps) continue;

    const name = rawLine.match(/^(\s*)-\s*name:\s*["']?([a-zA-Z0-9._-]+)["']?\s*(?:#.*)?$/)?.[2];
    if (name !== undefined) {
      if (appIndent === null) appIndent = indent;
      if (indent === appIndent) {
        entries.push({ name, line: index + 1 });
      }
    }
  }

  return entries;
}

export function SpecPage() {
  const spec = useSpec();
  const save = useSaveSpec();
  const reconcile = useReconcile();
  const [draft, setDraft] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [copiedPath, setCopiedPath] = useState(false);
  const [copiedYaml, setCopiedYaml] = useState(false);
  const [lineWrapping, setLineWrapping] = useState(false);
  const [isExpanded, setIsExpanded] = useState(false);
  const [cursor, setCursor] = useState({ line: 1, col: 1 });

  const editorRef = useRef<YamlEditorHandle | null>(null);

  const original = spec.data?.yaml ?? "";
  const text = draft ?? original;
  const dirty = draft !== null && draft !== original;
  const error =
    save.error instanceof ApiError ? save.error : reconcile.error instanceof ApiError ? reconcile.error : null;

  const lineCount = useMemo(() => (text === "" ? 1 : text.split("\n").length), [text]);
  const appEntries = useMemo(() => parseAppEntries(text), [text]);
  const isMac = useMemo(() => typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform), []);

  const activeAppName = useMemo(() => {
    let current: string | null = null;
    for (const entry of appEntries) {
      if (entry.line <= cursor.line) {
        current = entry.name;
      } else {
        break;
      }
    }
    return current;
  }, [appEntries, cursor.line]);

  useUnsavedGuard(dirty);

  const onSave = () => {
    if (!dirty || save.isPending) return;
    setNotice(null);
    save.mutate(text, {
      onSuccess: () => {
        setDraft(null);
        setNotice("Saved apps.yaml. The daemon is reconciling the fleet.");
      },
    });
  };

  const saveHandlerRef = useRef(onSave);
  saveHandlerRef.current = onSave;

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape" && isExpanded) {
        event.preventDefault();
        setIsExpanded(false);
        return;
      }
      if (event.defaultPrevented) return;
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "s") {
        event.preventDefault();
        saveHandlerRef.current();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [isExpanded]);

  const jumpToLine = (line: number) => {
    setCursor({ line, col: 1 });
    editorRef.current?.revealLine(line);
  };

  const handleCopyPath = async () => {
    if (!spec.data?.path) return;
    try {
      await navigator.clipboard.writeText(spec.data.path);
      setCopiedPath(true);
      setTimeout(() => setCopiedPath(false), 1600);
    } catch {
      // Ignore clipboard failures in restricted contexts
    }
  };

  const handleCopyYaml = async () => {
    try {
      await navigator.clipboard.writeText(text);
      setCopiedYaml(true);
      setTimeout(() => setCopiedYaml(false), 1600);
    } catch {
      // Ignore clipboard failures in restricted contexts
    }
  };

  return (
    <div className="flex h-[calc(100dvh-6.5rem)] min-h-[32rem] flex-col">
      <PageHead>
        <div>
          <h1>apps.yaml</h1>
          <PageSub>Your changes will be checked before they're applied.</PageSub>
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
            {dirty ? (
              <Button type="button" variant="ghost" disabled={save.isPending} onClick={() => setDraft(null)}>
                <RotateCcw aria-hidden="true" />
                Discard
              </Button>
            ) : null}
            <Button type="button" variant="primary" disabled={!dirty || save.isPending} onClick={onSave}>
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
        <>
          {isExpanded ? (
            <div
              aria-hidden="true"
              onClick={() => setIsExpanded(false)}
              className="fixed inset-0 z-40 bg-background/80 backdrop-blur-xs"
            />
          ) : null}

          <Card
            className={
              isExpanded
                ? "fixed inset-4 z-50 flex flex-col overflow-hidden shadow-xl !p-0"
                : "flex min-h-0 flex-1 flex-col overflow-hidden !p-0"
            }
          >
            <CardContent className="flex min-h-0 flex-1 flex-col !p-0">
              {/* Primary Card Header */}
              <DesiredStateHeader
                path={spec.data.path}
                lineCount={lineCount}
                dirty={dirty}
                copiedPath={copiedPath}
                copiedYaml={copiedYaml}
                lineWrapping={lineWrapping}
                isExpanded={isExpanded}
                onCopyPath={() => void handleCopyPath()}
                onCopyYaml={() => void handleCopyYaml()}
                onToggleWrapping={() => setLineWrapping((prev) => !prev)}
                onToggleExpanded={() => setIsExpanded((prev) => !prev)}
              />

              {/* Integrated App Jump Sub-Bar */}
              {appEntries.length > 0 ? (
                <DefinedApps entries={appEntries} activeAppName={activeAppName} onJump={jumpToLine} />
              ) : null}

              {/* Full-Height CodeMirror Viewport */}
              <div className="relative flex min-h-0 flex-1 flex-col overflow-hidden [&_.cm-editor]:h-full [&_.cm-editor]:flex-1 [&_.cm-editor]:outline-none [&_.cm-scroller]:overflow-auto">
                <Suspense fallback={<div className="min-h-0 flex-1 animate-pulse bg-surface-2/40" />}>
                  <YamlEditor
                    ref={editorRef}
                    value={text}
                    lineWrapping={lineWrapping}
                    onCursorChange={setCursor}
                    onChange={setDraft}
                    onSave={onSave}
                  />
                </Suspense>
              </div>

              {/* Status Footer Bar */}
              <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border bg-surface px-4 py-2 text-[11.5px] text-muted">
                <span>
                  {dirty
                    ? "Validation runs across the entire schema before atomic replacement."
                    : "Edit directly or paste YAML."}
                </span>

                <div className="flex items-center gap-3">
                  <span className="font-mono text-[11px] text-muted/85">
                    Ln {cursor.line}, Col {cursor.col}
                  </span>
                  <span aria-hidden="true" className="h-3 w-px bg-border" />
                  {dirty ? (
                    <>
                      <button
                        type="button"
                        onClick={() => setDraft(null)}
                        disabled={save.isPending}
                        className="font-medium text-muted underline decoration-border underline-offset-4 transition-colors hover:text-foreground"
                      >
                        Revert
                      </button>
                      <span aria-hidden="true" className="h-3 w-px bg-border" />
                    </>
                  ) : null}
                  <span className="inline-flex items-center gap-1.5">
                    <span>Save</span>
                    <kbd className="inline-flex h-5 items-center rounded border border-border bg-surface-2 px-1.5 font-mono text-[10.5px] text-muted">
                      {isMac ? "⌘ + S" : "Ctrl+S"}
                    </kbd>
                  </span>
                </div>
              </div>
            </CardContent>
          </Card>
        </>
      )}
    </div>
  );
}
