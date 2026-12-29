import { autocompletion } from "@codemirror/autocomplete";
import { indentWithTab } from "@codemirror/commands";
import { yaml } from "@codemirror/lang-yaml";
import { HighlightStyle, indentUnit, syntaxHighlighting } from "@codemirror/language";
import { EditorState, Prec } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { tags } from "@lezer/highlight";
import { basicSetup } from "codemirror";
import { FileCode, UploadSimple, WarningCircle } from "@phosphor-icons/react";
import { useEffect, useMemo, useRef } from "react";

import type { ImportNotice } from "@/api/client";
import { Button } from "@/components/ui/button";
import { createComposeCompletionSource, nextFreeManagedPorts } from "./compose-completions";

const highlight = HighlightStyle.define([
  { tag: [tags.propertyName, tags.definition(tags.propertyName)], color: "var(--color-blue)" },
  { tag: [tags.string, tags.special(tags.string)], color: "var(--color-green)" },
  { tag: [tags.number, tags.bool, tags.null, tags.atom], color: "var(--color-amber)" },
  { tag: tags.comment, color: "var(--color-muted)", fontStyle: "italic" },
  { tag: [tags.punctuation, tags.bracket, tags.separator], color: "var(--color-fg-2)" },
]);

const theme = EditorView.theme({
  "&": {
    height: "100%",
    minHeight: "20rem",
    maxHeight: "34rem",
    backgroundColor: "transparent",
    color: "var(--color-fg)",
    fontSize: "12.5px",
  },
  "&.cm-focused": { outline: "none" },
  ".cm-scroller": {
    overflow: "auto",
    padding: "0.75rem 0",
    fontFamily: "var(--font-mono)",
    lineHeight: "1.6",
  },
  ".cm-content": {
    minHeight: "18rem",
    padding: "0 !important",
    margin: "0 !important",
    caretColor: "var(--color-fg)",
  },
  ".cm-line": { padding: "0 1rem 0 0.75rem" },
  ".cm-gutters": {
    backgroundColor: "var(--color-surface-2)",
    borderRight: "1px solid var(--color-border)",
    color: "var(--color-muted)",
  },
  ".cm-lineNumbers .cm-gutterElement": {
    minWidth: "2.75rem",
    padding: "0 0.65rem 0 0.85rem",
  },
  ".cm-activeLine": {
    backgroundColor: "color-mix(in srgb, var(--color-fg) 4%, transparent)",
  },
  ".cm-activeLineGutter": {
    backgroundColor: "color-mix(in srgb, var(--color-fg) 6%, transparent)",
    color: "var(--color-fg-2)",
  },
  ".cm-selectionBackground, &.cm-focused .cm-selectionBackground, ::selection": {
    backgroundColor: "color-mix(in srgb, var(--color-blue) 24%, transparent)",
  },
  ".cm-cursor, .cm-dropCursor": { borderLeftColor: "var(--color-fg)" },
  ".cm-tooltip": {
    backgroundColor: "var(--color-surface)",
    border: "1px solid var(--color-border)",
    borderRadius: "6px",
    color: "var(--color-fg)",
    boxShadow: "0 8px 24px color-mix(in srgb, black 18%, transparent)",
  },
  ".cm-tooltip-autocomplete > ul > li[aria-selected]": {
    backgroundColor: "var(--color-surface-2)",
    color: "var(--color-fg)",
  },
  ".cm-completionDetail": {
    color: "var(--color-muted)",
    fontSize: "11px",
    marginLeft: "0.75rem",
  },
});

function buildExampleYaml(deployment: string, port: number, dnsSuffix: string): string {
  const host = dnsSuffix ? `${deployment || "app"}.${dnsSuffix}` : `${deployment || "app"}.example.com`;
  return `services:
  db:
    image: postgres:16-alpine
    environment:
      POSTGRES_USER: app
      POSTGRES_PASSWORD: \${DB_PASSWORD:-changeme}
    volumes:
      - pgdata:/var/lib/postgresql/data

  web:
    image: nginx:alpine
    ports:
      - "${port}:80"
    depends_on:
      - db
    environment:
      DB_HOST: db
    labels:
      - platformd.host=${host}
`;
}

export function ComposeEditor({
  value,
  deployment,
  dnsSuffix,
  usedPorts,
  errors,
  onChange,
}: {
  value: string;
  deployment: string;
  dnsSuffix: string;
  usedPorts: number[];
  errors: ImportNotice[];
  onChange: (next: string) => void;
}) {
  const hostRef = useRef<HTMLDivElement | null>(null);
  const viewRef = useRef<EditorView | null>(null);
  const fileRef = useRef<HTMLInputElement | null>(null);
  const applying = useRef(false);

  const changeRef = useRef(onChange);
  const portsRef = useRef(usedPorts);
  const suffixRef = useRef(dnsSuffix);
  const deployRef = useRef(deployment);
  const initialValue = useRef(value);

  useEffect(() => {
    changeRef.current = onChange;
    portsRef.current = usedPorts;
    suffixRef.current = dnsSuffix;
    deployRef.current = deployment;
  }, [onChange, usedPorts, dnsSuffix, deployment]);

  const freePorts = useMemo(() => nextFreeManagedPorts(usedPorts, value, 4), [usedPorts, value]);

  useEffect(() => {
    const parent = hostRef.current;
    if (!parent) return;

    const source = createComposeCompletionSource(
      () => portsRef.current,
      () => suffixRef.current,
      () => deployRef.current,
    );

    const view = new EditorView({
      parent,
      state: EditorState.create({
        doc: initialValue.current,
        extensions: [
          basicSetup,
          yaml(),
          autocompletion({ override: [source], activateOnTyping: true }),
          EditorState.tabSize.of(2),
          indentUnit.of("  "),
          Prec.highest(keymap.of([indentWithTab])),
          Prec.highest(syntaxHighlighting(highlight)),
          theme,
          EditorView.contentAttributes.of({
            "aria-label": "Docker Compose YAML editor",
            "aria-multiline": "true",
            spellcheck: "false",
          }),
          EditorView.updateListener.of((update) => {
            if (update.docChanged && !applying.current) {
              changeRef.current(update.state.doc.toString());
            }
          }),
        ],
      }),
    });

    viewRef.current = view;
    return () => {
      view.destroy();
      viewRef.current = null;
    };
  }, []);

  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    const current = view.state.doc.toString();
    if (current === value) return;
    applying.current = true;
    view.dispatch({ changes: { from: 0, to: current.length, insert: value } });
    applying.current = false;
  }, [value]);

  const handleFileUpload = async (file: File | undefined) => {
    if (!file) return;
    const text = await file.text();
    onChange(text);
  };

  return (
    <div className="flex flex-col">
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border bg-surface-2/25 px-4 py-2">
        <div className="flex flex-wrap items-center gap-1.5 text-[11.5px] text-muted">
          <span>Next free ports:</span>
          {freePorts.length > 0 ? (
            freePorts.map((port) => (
              <span
                key={port}
                className="rounded border border-border bg-bg px-1.5 py-px font-mono text-[11px] tabular-nums text-fg-2"
              >
                {port}
              </span>
            ))
          ) : (
            <span className="text-red">none left in 8100–8199</span>
          )}
          <span className="ml-1 hidden text-faint sm:inline">· Press Ctrl+Space for autocomplete</span>
        </div>

        <div className="flex items-center gap-1.5">
          <input
            ref={fileRef}
            type="file"
            accept=".yml,.yaml,text/yaml"
            className="hidden"
            onChange={(event) => {
              void handleFileUpload(event.target.files?.[0]);
              event.target.value = "";
            }}
          />
          <Button
            type="button"
            variant="ghost"
            size="sm"
            className="h-7 gap-1 border border-border bg-bg px-2 text-[11.5px]"
            onClick={() => fileRef.current?.click()}
          >
            <UploadSimple className="size-3" aria-hidden="true" />
            UploadSimple .yml
          </Button>
          <Button
            type="button"
            variant="ghost"
            size="sm"
            className="h-7 gap-1 border border-border bg-bg px-2 text-[11.5px]"
            onClick={() => onChange(buildExampleYaml(deployment, freePorts[0] ?? 8100, dnsSuffix))}
          >
            <FileCode className="size-3" aria-hidden="true" />
            Load example
          </Button>
        </div>
      </div>

      <div ref={hostRef} className="min-h-[20rem] overflow-hidden bg-surface-2/30" />

      {errors.length > 0 ? (
        <div className="border-t border-border bg-red-soft/50 px-4 py-2.5" role="alert">
          <ul className="m-0 flex list-none flex-col gap-1 p-0 text-[12px] text-red">
            {errors.map((err, idx) => (
              <li key={idx} className="flex items-start gap-2">
                <WarningCircle className="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
                <span>
                  {err.service ? <strong className="font-mono">{err.service}: </strong> : null}
                  {err.message}
                </span>
              </li>
            ))}
          </ul>
        </div>
      ) : null}
    </div>
  );
}
