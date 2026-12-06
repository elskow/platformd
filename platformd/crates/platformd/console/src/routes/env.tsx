import { Link } from "@tanstack/react-router";
import { lazy, Suspense, useEffect, useMemo, useRef, useState } from "react";
import { Check, CircleCheck, CircleX, GitBranch, LoaderCircle, Plus, RotateCcw, SlidersHorizontal } from "lucide-react";

import { ApiError } from "../api/client";
import { useApp, useEnv, useSaveEnv, useSession } from "../api/hooks";
import { analyzeEnvContent } from "../lib/env-analysis";
import { useUnsavedGuard } from "../lib/use-unsaved-guard";
import { EnvCardHeader } from "@/components/env/env-card-header";
import type { EnvEditorHandle } from "@/components/env/env-editor";
import { FieldError } from "@/components/field";
import { Notice } from "@/components/notice";
import { PageActions, PageHead, PageSub } from "@/components/page";
import { EditorCardSkeleton } from "@/components/skeletons";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";

const EnvEditor = lazy(() => import("@/components/env/env-editor").then((module) => ({ default: module.EnvEditor })));

export function EnvPage({ name }: { name: string }) {
  const session = useSession();
  const env = useEnv(name);
  const detail = useApp(name, false);
  const save = useSaveEnv();
  const [draft, setDraft] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [masked, setMasked] = useState(false);
  const [lineWrapping, setLineWrapping] = useState(false);
  const [isExpanded, setIsExpanded] = useState(false);
  const [cursor, setCursor] = useState({ line: 1, col: 1 });

  const editorRef = useRef<EnvEditorHandle | null>(null);

  const original = env.data?.content ?? "";
  const text = draft ?? original;
  const dirty = draft !== null && draft !== original;
  const error = save.error instanceof ApiError ? save.error : null;
  const canOperate = session.data?.can_operate ?? false;
  const requiredEnv = detail.data?.required_env ?? [];
  const missingEnv = new Set(detail.data?.missing_env ?? []);

  const lineCount = useMemo(() => (text === "" ? 1 : text.split("\n").length), [text]);
  const analysis = useMemo(() => analyzeEnvContent(text), [text]);
  const isMac = useMemo(() => typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform), []);

  const activeKeyName = useMemo(() => {
    let current: string | null = null;
    for (const entry of analysis.entries) {
      if (entry.line <= cursor.line) {
        current = entry.key;
      } else {
        break;
      }
    }
    return current;
  }, [analysis.entries, cursor.line]);

  useUnsavedGuard(dirty);

  const onSave = () => {
    if (!canOperate || !dirty || save.isPending) return;
    setNotice(null);
    save.mutate(
      { name, content: text },
      {
        onSuccess: () => {
          setDraft(null);
          setNotice(`Saved ${name}.env. Changes take effect on the next reconcile.`);
        },
      },
    );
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
      if (event.defaultPrevented || !canOperate) return;
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "s") {
        event.preventDefault();
        saveHandlerRef.current();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [canOperate, isExpanded]);

  const jumpToLine = (line: number) => {
    setCursor({ line, col: 1 });
    editorRef.current?.revealLine(line);
  };

  const handleCopyEnv = async () => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      setTimeout(() => setCopied(false), 1600);
    } catch {
      // Ignore clipboard failures in restricted contexts
    }
  };

  const insertMissingKeys = () => {
    const existingKeys = new Set(analysis.entries.map((entry) => entry.key));
    const toAdd = missingEnv.size > 0 ? requiredEnv.filter((key) => missingEnv.has(key) && !existingKeys.has(key)) : [];
    if (toAdd.length === 0) return;
    const prefix = text.length > 0 && !text.endsWith("\n") ? `${text}\n` : text;
    const next = `${prefix}${toAdd.map((key) => `${key}=`).join("\n")}\n`;
    setDraft(next);
  };

  const hasSyntaxWarning = analysis.invalidLine !== null || analysis.duplicateCount > 0;

  return (
    <div className="flex h-[calc(100dvh-6.5rem)] min-h-[32rem] flex-col">
      <PageHead>
        <div>
          <div className="mb-1 flex items-center gap-1.5 text-[12px] text-muted">
            <Link to="/apps" className="text-muted transition-colors hover:text-fg">
              Apps
            </Link>
            <span className="text-faint">/</span>
            <Link to="/apps/$name" params={{ name }} className="font-mono text-muted transition-colors hover:text-fg">
              {name}
            </Link>
            <span className="text-faint">/</span>
            <span className="text-fg-2">Secrets</span>
          </div>
          <h1>Secrets</h1>
          <PageSub>
            Environment variables for <code className="font-mono">{name}</code>. Written to disk before the next
            reconcile.
          </PageSub>
        </div>

        <PageActions>
          {detail.data?.project ? (
            <Button variant="default" size="sm" asChild>
              <Link to="/apps" hash={`deploy-${detail.data.project}`}>
                <GitBranch aria-hidden="true" />
                Open deployment
              </Link>
            </Button>
          ) : (
            <Button variant="default" size="sm" asChild>
              <Link to="/apps/$name/edit" params={{ name }}>
                <SlidersHorizontal aria-hidden="true" />
                Configure
              </Link>
            </Button>
          )}
          {canOperate && dirty ? (
            <Button type="button" variant="ghost" size="sm" disabled={save.isPending} onClick={() => setDraft(null)}>
              <RotateCcw aria-hidden="true" />
              Discard
            </Button>
          ) : null}
          {canOperate ? (
            <Button type="button" variant="primary" size="sm" disabled={!dirty || save.isPending} onClick={onSave}>
              {save.isPending ? (
                <LoaderCircle aria-hidden="true" className="motion-safe:animate-spin" />
              ) : (
                <Check aria-hidden="true" />
              )}
              {save.isPending ? "Saving…" : "Save secrets"}
            </Button>
          ) : null}
        </PageActions>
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
              <EnvCardHeader
                name={name}
                entryCount={analysis.entries.length}
                lineCount={lineCount}
                canOperate={canOperate}
                dirty={dirty}
                hasSyntaxWarning={hasSyntaxWarning}
                masked={masked}
                onToggleMasked={() => setMasked((prev) => !prev)}
                copied={copied}
                onCopy={() => void handleCopyEnv()}
                lineWrapping={lineWrapping}
                onToggleLineWrapping={() => setLineWrapping((prev) => !prev)}
                isExpanded={isExpanded}
                onToggleExpanded={() => setIsExpanded((prev) => !prev)}
              />

              {requiredEnv.length > 0 ? (
                <div className="flex flex-wrap items-center gap-1.5 border-b border-border bg-surface-2/35 px-4 py-2">
                  <span className="mr-0.5 text-[11.5px] font-medium text-muted">Required</span>
                  {requiredEnv.map((key) => {
                    const missing = missingEnv.has(key);
                    return (
                      <span
                        key={key}
                        className={`inline-flex items-center gap-1.5 rounded-md border px-2 py-0.5 font-mono text-[11.5px] ${
                          missing
                            ? "border-[color-mix(in_srgb,var(--color-red)_35%,var(--color-border))] bg-red-soft text-red"
                            : "border-[color-mix(in_srgb,var(--color-green)_35%,var(--color-border))] bg-green-soft text-green"
                        }`}
                      >
                        {missing ? (
                          <CircleX aria-hidden="true" className="size-3" />
                        ) : (
                          <CircleCheck aria-hidden="true" className="size-3" />
                        )}
                        {key}
                      </span>
                    );
                  })}
                  <div className="ml-auto flex items-center gap-2">
                    <span className="text-[11px] text-muted">
                      {requiredEnv.length - missingEnv.size} of {requiredEnv.length} present
                    </span>
                    {canOperate && missingEnv.size > 0 ? (
                      <Button
                        type="button"
                        variant="ghost"
                        size="sm"
                        className="h-6 gap-1 border border-border bg-bg px-2 text-[11px]"
                        onClick={insertMissingKeys}
                      >
                        <Plus aria-hidden="true" className="size-3" />
                        Insert missing
                      </Button>
                    ) : null}
                  </div>
                </div>
              ) : null}

              {/* Integrated Key Jump Sub-Bar */}
              {analysis.entries.length > 0 ? (
                <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2/35 px-4 py-2">
                  <div className="flex flex-wrap items-center gap-1.5">
                    <span className="mr-0.5 text-[11.5px] font-medium text-muted">Keys</span>
                    <span className="mr-1 inline-flex h-4.5 min-w-4.5 items-center justify-center rounded-full border border-border bg-surface px-1.5 font-mono text-[10.5px] text-muted">
                      {analysis.entries.length}
                    </span>
                    {analysis.entries.map((entry) => {
                      const isActive = activeKeyName === entry.key;
                      return (
                        <button
                          key={`${entry.key}-${entry.line}`}
                          type="button"
                          onClick={() => jumpToLine(entry.line)}
                          title={
                            entry.duplicate
                              ? `Duplicate key ${entry.key} on line ${entry.line}`
                              : `Jump to ${entry.key} (line ${entry.line})`
                          }
                          className={`inline-flex items-center gap-1.5 rounded-md border px-2 py-0.5 font-mono text-[11.5px] transition-colors ${
                            entry.duplicate
                              ? "border-amber-500/40 bg-amber-500/10 text-amber-700 dark:text-amber-300"
                              : isActive
                                ? "border-fg-2/35 bg-surface text-fg shadow-2xs"
                                : "border-border/80 bg-surface/60 text-muted hover:border-fg-2/25 hover:bg-surface hover:text-fg"
                          }`}
                        >
                          <span>{entry.key}</span>
                          <span className="text-[10.5px] opacity-65">:{entry.line}</span>
                        </button>
                      );
                    })}
                  </div>
                  <span className="hidden font-mono text-[11px] text-muted/80 sm:inline">Jump to key</span>
                </div>
              ) : null}

              {/* Full-Height CodeMirror Viewport */}
              <div className="relative flex min-h-0 flex-1 flex-col overflow-hidden [&_.cm-editor]:h-full [&_.cm-editor]:flex-1 [&_.cm-editor]:outline-none [&_.cm-scroller]:overflow-auto">
                <Suspense fallback={<div className="min-h-0 flex-1 animate-pulse bg-surface-2/40" />}>
                  <EnvEditor
                    ref={editorRef}
                    value={text}
                    readOnly={!canOperate}
                    masked={masked}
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
                  {analysis.invalidLine !== null ? (
                    <span className="text-amber-700 dark:text-amber-300">
                      Line {analysis.invalidLine} is missing an <code className="font-mono">=</code> separator.
                    </span>
                  ) : analysis.duplicateCount > 0 ? (
                    <span className="text-amber-700 dark:text-amber-300">
                      {analysis.duplicateCount} duplicate {analysis.duplicateCount === 1 ? "key" : "keys"} detected —
                      later definitions override earlier ones.
                    </span>
                  ) : !canOperate ? (
                    "Read-only view: saving requires the operator role."
                  ) : (
                    "KEY=value pairs, one per line. # comments supported."
                  )}
                </span>

                <div className="flex items-center gap-3">
                  <span className="font-mono text-[11px] text-muted/85">
                    Ln {cursor.line}, Col {cursor.col}
                  </span>
                  {canOperate ? (
                    <>
                      <span aria-hidden="true" className="h-3 w-px bg-border" />
                      {dirty ? (
                        <>
                          <button
                            type="button"
                            onClick={() => setDraft(null)}
                            disabled={save.isPending}
                            className="font-medium text-muted underline decoration-border underline-offset-4 transition-colors hover:text-fg"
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
                    </>
                  ) : null}
                </div>
              </div>
            </CardContent>
          </Card>
        </>
      )}
    </div>
  );
}
