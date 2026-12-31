import { indentWithTab } from "@codemirror/commands";
import { yaml } from "@codemirror/lang-yaml";
import { HighlightStyle, indentUnit, syntaxHighlighting } from "@codemirror/language";
import { Compartment, EditorState, Prec } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { tags } from "@lezer/highlight";
import { basicSetup } from "codemirror";
import { forwardRef, useEffect, useImperativeHandle, useRef } from "react";

export interface YamlEditorHandle {
  revealLine(line: number): void;
}

interface YamlEditorProps {
  value: string;
  lineWrapping?: boolean;
  onCursorChange?: (pos: { line: number; col: number }) => void;
  onChange: (value: string) => void;
  onSave: () => void;
}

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
    backgroundColor: "transparent",
    color: "var(--color-fg)",
    fontSize: "12.5px",
  },
  "&.cm-focused": {
    outline: "none",
  },
  ".cm-scroller": {
    overflow: "auto",
    padding: "0.75rem 0",
    fontFamily: "var(--font-mono)",
    lineHeight: "1.6",
  },
  ".cm-content": {
    minHeight: "100%",
    padding: "0 !important",
    margin: "0 !important",
    caretColor: "var(--color-fg)",
  },
  ".cm-line": {
    padding: "0 1rem 0 0.75rem",
  },
  ".cm-widgetBuffer": {
    display: "inline !important",
    verticalAlign: "text-top",
  },
  ".cm-gutters": {
    minHeight: "100%",
    padding: "0 !important",
    margin: "0 !important",
    backgroundColor: "var(--color-surface-2)",
    borderRight: "1px solid var(--color-border)",
    color: "var(--color-muted)",
  },
  ".cm-gutter": {
    padding: "0 !important",
    margin: "0 !important",
  },
  ".cm-lineNumbers .cm-gutterElement": {
    minWidth: "3.25rem",
    padding: "0 0.75rem 0 1rem",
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
  ".cm-cursor, .cm-dropCursor": {
    borderLeftColor: "var(--color-fg)",
  },
  ".cm-panels": {
    backgroundColor: "var(--color-surface)",
    borderColor: "var(--color-border)",
    color: "var(--color-fg)",
  },
  ".cm-panels.cm-panels-top": {
    borderBottom: "1px solid var(--color-border)",
  },
  ".cm-searchMatch": {
    backgroundColor: "color-mix(in srgb, var(--color-amber) 22%, transparent)",
  },
  ".cm-searchMatch.cm-searchMatch-selected": {
    backgroundColor: "color-mix(in srgb, var(--color-amber) 38%, transparent)",
  },
  ".cm-tooltip": {
    backgroundColor: "var(--color-surface)",
    border: "1px solid var(--color-border)",
    color: "var(--color-fg)",
  },
  ".cm-textfield": {
    backgroundColor: "var(--color-surface-2)",
    border: "1px solid var(--color-border-strong)",
    borderRadius: "4px",
    color: "var(--color-fg)",
  },
  ".cm-button": {
    backgroundImage: "none",
    backgroundColor: "var(--color-surface-3)",
    border: "1px solid var(--color-border)",
    borderRadius: "4px",
    color: "var(--color-fg-2)",
  },
  ".cm-scroller::-webkit-scrollbar": {
    width: "10px",
    height: "10px",
  },
  ".cm-scroller::-webkit-scrollbar-thumb": {
    backgroundColor: "var(--color-border-strong)",
    borderRadius: "999px",
  },
  ".cm-scroller::-webkit-scrollbar-track": {
    backgroundColor: "transparent",
  },
});

export const YamlEditor = forwardRef<YamlEditorHandle, YamlEditorProps>(function YamlEditor(
  { value, lineWrapping = false, onCursorChange, onChange, onSave },
  ref,
) {
  const host = useRef<HTMLDivElement | null>(null);
  const editor = useRef<EditorView | null>(null);
  const wrapCompartment = useRef(new Compartment());
  const changeRef = useRef(onChange);
  const saveRef = useRef(onSave);
  const cursorRef = useRef(onCursorChange);
  const initialValue = useRef(value);
  const initialWrap = useRef(lineWrapping);
  const applying = useRef(false);

  useEffect(() => {
    changeRef.current = onChange;
    saveRef.current = onSave;
    cursorRef.current = onCursorChange;
  }, [onChange, onSave, onCursorChange]);

  useImperativeHandle(
    ref,
    () => ({
      revealLine(line) {
        const view = editor.current;
        if (!view) return;
        const target = Math.min(Math.max(1, line), view.state.doc.lines);
        const info = view.state.doc.line(target);
        view.dispatch({
          selection: { anchor: info.from, head: info.to },
          scrollIntoView: true,
        });
        view.focus();
      },
    }),
    [],
  );

  useEffect(() => {
    const parent = host.current;
    if (!parent) return;

    const view = new EditorView({
      parent,
      state: EditorState.create({
        doc: initialValue.current,
        extensions: [
          basicSetup,
          yaml(),
          wrapCompartment.current.of(initialWrap.current ? EditorView.lineWrapping : []),
          EditorState.tabSize.of(2),
          indentUnit.of("  "),
          Prec.highest(
            keymap.of([
              {
                key: "Mod-s",
                preventDefault: true,
                run: () => {
                  saveRef.current();
                  return true;
                },
              },
              indentWithTab,
            ]),
          ),
          Prec.highest(syntaxHighlighting(highlight)),
          theme,
          EditorView.contentAttributes.of({
            "aria-label": "apps.yaml contents",
            "aria-multiline": "true",
            autocapitalize: "off",
            autocomplete: "off",
            autocorrect: "off",
            spellcheck: "false",
          }),
          EditorView.updateListener.of((update) => {
            if (update.docChanged && !applying.current) {
              changeRef.current(update.state.doc.toString());
            }
            if ((update.selectionSet || update.docChanged) && cursorRef.current) {
              const head = update.state.selection.main.head;
              const line = update.state.doc.lineAt(head);
              cursorRef.current({ line: line.number, col: head - line.from + 1 });
            }
          }),
        ],
      }),
    });

    editor.current = view;
    return () => {
      view.destroy();
      editor.current = null;
    };
  }, []);

  useEffect(() => {
    const view = editor.current;
    if (!view) return;
    view.dispatch({
      effects: wrapCompartment.current.reconfigure(lineWrapping ? EditorView.lineWrapping : []),
    });
  }, [lineWrapping]);

  useEffect(() => {
    const view = editor.current;
    if (!view) return;
    const current = view.state.doc.toString();
    if (current === value) return;
    applying.current = true;
    view.dispatch({
      changes: { from: 0, to: current.length, insert: value },
    });
    applying.current = false;
  }, [value]);

  return <div ref={host} className="h-full min-h-0 flex-1 overflow-hidden bg-surface-2/50" />;
});
