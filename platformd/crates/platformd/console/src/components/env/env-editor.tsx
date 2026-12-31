import { syntaxHighlighting } from "@codemirror/language";
import { Compartment, EditorState, Prec } from "@codemirror/state";
import { EditorView, keymap, placeholder as cmPlaceholder } from "@codemirror/view";
import { basicSetup } from "codemirror";
import { forwardRef, useEffect, useImperativeHandle, useRef } from "react";

import { envLanguage, highlight, maskValuesPlugin, theme } from "./env-editor-extensions";

export interface EnvEditorHandle {
  revealLine(line: number): void;
}

interface EnvEditorProps {
  value: string;
  readOnly?: boolean;
  masked?: boolean;
  lineWrapping?: boolean;
  placeholder?: string;
  onCursorChange?: (pos: { line: number; col: number }) => void;
  onChange: (value: string) => void;
  onSave: () => void;
}

export const EnvEditor = forwardRef<EnvEditorHandle, EnvEditorProps>(function EnvEditor(
  {
    value,
    readOnly = false,
    masked = false,
    lineWrapping = false,
    placeholder = "DATABASE_URL=postgres://...\n# Lines starting with # are ignored",
    onCursorChange,
    onChange,
    onSave,
  },
  ref,
) {
  const host = useRef<HTMLDivElement | null>(null);
  const editor = useRef<EditorView | null>(null);
  const wrapCompartment = useRef(new Compartment());
  const readOnlyCompartment = useRef(new Compartment());
  const maskCompartment = useRef(new Compartment());

  const changeRef = useRef(onChange);
  const saveRef = useRef(onSave);
  const cursorRef = useRef(onCursorChange);
  const initialValue = useRef(value);
  const initialWrap = useRef(lineWrapping);
  const initialReadOnly = useRef(readOnly);
  const initialMasked = useRef(masked);
  const initialPlaceholder = useRef(placeholder);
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
          envLanguage,
          cmPlaceholder(initialPlaceholder.current),
          wrapCompartment.current.of(initialWrap.current ? EditorView.lineWrapping : []),
          readOnlyCompartment.current.of([
            EditorState.readOnly.of(initialReadOnly.current),
            EditorView.editable.of(!initialReadOnly.current),
          ]),
          maskCompartment.current.of(initialMasked.current ? maskValuesPlugin : []),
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
            ]),
          ),
          Prec.highest(syntaxHighlighting(highlight)),
          theme,
          EditorView.contentAttributes.of({
            "aria-label": "Environment variables",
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
    view.dispatch({
      effects: readOnlyCompartment.current.reconfigure([
        EditorState.readOnly.of(readOnly),
        EditorView.editable.of(!readOnly),
      ]),
    });
  }, [readOnly]);

  useEffect(() => {
    const view = editor.current;
    if (!view) return;
    view.dispatch({
      effects: maskCompartment.current.reconfigure(masked ? maskValuesPlugin : []),
    });
  }, [masked]);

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
