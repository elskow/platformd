import { Link } from "@tanstack/react-router";
import { lazy, Suspense, useEffect, useMemo, useRef, useState } from "react";
import {
  ArrowCounterClockwise,
  Check,
  CheckCircle,
  CircleNotch,
  GitBranch,
  Plus,
  SlidersHorizontal,
  Warning,
  XCircle,
} from "@phosphor-icons/react";

import { ApiError } from "../api/client";
import { useApp, useEnv, useSaveEnv, useSession } from "../api/hooks";
import { analyzeEnvContent } from "../lib/env-analysis";
import { useUnsavedGuard } from "../lib/use-unsaved-guard";
import { EnvCardHeader } from "@/components/env/env-card-header";
import type { EnvEditorHandle } from "@/components/env/env-editor";
import { EmptyState, PageActions, PageBreadcrumb, PageHead, PageSub } from "@/components/page";
import { EditorCardSkeleton } from "@/components/skeletons";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Skeleton } from "@/components/ui/skeleton";
import { useToast } from "@/components/ui/toast";
import { errorMessage } from "@/lib/errors";

const EnvEditor = lazy(() => import("@/components/env/env-editor").then((module) => ({ default: module.EnvEditor })));

export function EnvPage({ name }: { name: string }) {
  const session = useSession();
  const env = useEnv(name);
  const detail = useApp(name, false);
  const save = useSaveEnv();
  const toast = useToast();
  const [draft, setDraft] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [masked, setMasked] = useState(false);
  const [lineWrapping, setLineWrapping] = useState(false);
  const [isExpanded, setIsExpanded] = useState(false);
  const [cursor, setCursor] = useState({ line: 1, col: 1 });

  const editorRef = useRef<EnvEditorHandle | null>(null);

  const original = env.data?.content ?? "";
  const text = draft ?? original;
  const dirty = draft !== null && draft !== original;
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
    save.mutate(
      { name, content: text },
      {
        onSuccess: (res) => {
          setDraft(null);
          toast.success(
            res.restarted
              ? `Saved ${name}.env and restarted ${name}.`
              : `Saved ${name}.env. Changes take effect on the next start.`,
          );
        },
        onError: (error) => toast.error(errorMessage(error, `Could not save ${name}.env.`)),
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
    <div className="flex min-h-[26rem] flex-1 flex-col [@media(min-width:821px)]:h-[calc(100dvh-8.5rem)] [@media(min-width:821px)]:min-h-[32rem]">
      <PageHead className="mb-5">
        <div>
          <PageBreadcrumb
            items={[
              { label: "Apps", to: "/apps" },
              { label: name, to: "/apps/$name", params: { name }, mono: true },
              { label: "Secrets" },
            ]}
          />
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
              <ArrowCounterClockwise aria-hidden="true" />
              Discard
            </Button>
          ) : null}
          {canOperate ? (
            <Button type="button" variant="primary" size="sm" disabled={!dirty || save.isPending} onClick={onSave}>
              {save.isPending ? (
                <CircleNotch aria-hidden="true" className="motion-safe:animate-spin" />
              ) : (
                <Check aria-hidden="true" />
              )}
              {save.isPending ? "Saving…" : "Save secrets"}
            </Button>
          ) : null}
        </PageActions>
      </PageHead>

      {env.isPending ? (
        <EditorCardSkeleton />
      ) : env.isError ? (
        <EmptyState
          icon={<Warning aria-hidden="true" className="size-5" />}
          title={(env.error as ApiError).message}
          hint="Reading app secrets needs the operator role."
          action={
            <Button type="button" onClick={() => void env.refetch()}>
              <ArrowCounterClockwise aria-hidden="true" />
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
              className="fixed inset-0 z-40 bg-scrim backdrop-blur-xs"
            />
          ) : null}

          <Card
            className={
              isExpanded
                ? "fixed inset-4 z-50 flex flex-col shadow-pop"
                : "flex min-h-0 flex-1 flex-col"
            }
          >
            <CardContent className="flex min-h-0 flex-1 flex-col p-0">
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
                <div className="flex flex-wrap items-center gap-1.5 border-b border-border bg-surface-2/30 px-4 py-2">
                  <span className="mr-0.5 text-[12px] font-medium text-muted">Required</span>
                  {requiredEnv.map((key) => {
                    const missing = missingEnv.has(key);
                    return (
                      <Badge
                        key={key}
                        variant={missing ? "red" : "green"}
                        className="rounded-code font-mono text-[11px]"
                      >
                        {missing ? (
                          <XCircle aria-hidden="true" className="size-3" />
                        ) : (
                          <CheckCircle aria-hidden="true" className="size-3" />
                        )}
                        {key}
                      </Badge>
                    );
                  })}
                  <div className="ml-auto flex items-center gap-2">
                    <span className="text-[11px] text-muted">
                      {requiredEnv.length - missingEnv.size} of {requiredEnv.length} present
                    </span>
                    {canOperate && missingEnv.size > 0 ? (
                      <Button
                        type="button"
                        variant="default"
                        size="sm"
                        className="h-6 px-2 text-[11px]"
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
                <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2/30 px-4 py-2">
                  <div className="flex flex-wrap items-center gap-1.5">
                    <span className="mr-0.5 text-[12px] font-medium text-muted">Keys</span>
                    <span className="mr-1 inline-flex h-4.5 min-w-4.5 items-center justify-center rounded-full border border-border bg-surface px-1.5 font-mono text-[11px] text-muted">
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
                          className={`inline-flex cursor-pointer items-center gap-1.5 rounded-code border px-2 py-0.5 font-mono text-[12px] transition-colors ${
                            entry.duplicate
                              ? "border-amber-border bg-amber-soft text-amber"
                              : isActive
                                ? "border-border-strong bg-surface text-fg"
                                : "border-border bg-surface/60 text-muted hover:border-border-strong hover:bg-surface hover:text-fg"
                          }`}
                        >
                          <span>{entry.key}</span>
                          <span className="text-[11px] opacity-65">:{entry.line}</span>
                        </button>
                      );
                    })}
                  </div>
                  <span className="hidden font-mono text-[11px] text-muted/80 sm:inline">Jump to key</span>
                </div>
              ) : null}

              {/* Full-Height CodeMirror Viewport */}
              <div className="relative flex min-h-[20rem] flex-1 flex-col overflow-hidden [&_.cm-editor]:h-full [&_.cm-editor]:flex-1 [&_.cm-editor]:outline-none [&_.cm-scroller]:overflow-auto [@media(min-width:821px)]:min-h-0">
                <Suspense fallback={<Skeleton className="min-h-0 flex-1 rounded-none" />}>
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
              <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border bg-surface px-4 py-2 text-[12px] text-muted">
                <span>
                  {analysis.invalidLine !== null ? (
                    <span className="text-amber">
                      Line {analysis.invalidLine} is missing an <code className="font-mono">=</code> separator.
                    </span>
                  ) : analysis.duplicateCount > 0 ? (
                    <span className="text-amber">
                      {analysis.duplicateCount} duplicate {analysis.duplicateCount === 1 ? "key" : "keys"} detected,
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
                        <kbd className="inline-flex h-5 items-center rounded-code border border-border bg-surface-2 px-1.5 font-mono text-[11px] text-muted">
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
