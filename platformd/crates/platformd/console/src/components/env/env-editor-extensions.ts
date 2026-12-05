import { HighlightStyle, StreamLanguage } from "@codemirror/language";
import { RangeSetBuilder } from "@codemirror/state";
import {
  Decoration,
  type DecorationSet,
  EditorView,
  ViewPlugin,
  type ViewUpdate,
  WidgetType,
} from "@codemirror/view";
import { tags } from "@lezer/highlight";

export const envLanguage = StreamLanguage.define<{ afterEquals: boolean }>({
  startState() {
    return { afterEquals: false };
  },
  token(stream, state) {
    if (stream.sol()) {
      state.afterEquals = false;
      stream.eatSpace();
      if (stream.peek() === "#") {
        stream.skipToEnd();
        return "comment";
      }
      if (stream.match(/^export(?=\s)/)) {
        return "keyword";
      }
      if (stream.match(/^[A-Za-z_][A-Za-z0-9_.-]*/)) {
        return "propertyName";
      }
    }

    if (!state.afterEquals) {
      stream.eatSpace();
      if (stream.eat("=")) {
        state.afterEquals = true;
        return "operator";
      }
      stream.next();
      return null;
    }

    const ch = stream.peek();
    if (ch === '"' || ch === "'") {
      const quote = stream.next();
      while (!stream.eol()) {
        const nextChar = stream.next();
        if (nextChar === "\\" && quote === '"') {
          stream.next();
        } else if (nextChar === quote) {
          break;
        }
      }
      return "string";
    }

    if (stream.match(/^\$\{[A-Za-z_][A-Za-z0-9_]*\}/) || stream.match(/^\$[A-Za-z_][A-Za-z0-9_]*/)) {
      return "variableName";
    }
    if (stream.match(/^(?:true|false|null)(?=\s*(?:#.*)?$)/i)) {
      return "bool";
    }
    if (stream.match(/^-?\d+(?:\.\d+)?(?=\s*(?:#.*)?$)/)) {
      return "number";
    }
    if (stream.match(/\s+#.*$/)) {
      return "comment";
    }

    stream.next();
    return "string";
  },
});

export const highlight = HighlightStyle.define([
  { tag: [tags.propertyName, tags.definition(tags.propertyName)], color: "var(--color-blue)" },
  { tag: [tags.keyword], color: "var(--color-muted)" },
  { tag: [tags.string, tags.special(tags.string)], color: "var(--color-green)" },
  { tag: [tags.number, tags.bool, tags.variableName], color: "var(--color-amber)" },
  { tag: tags.comment, color: "var(--color-muted)", fontStyle: "italic" },
  { tag: [tags.operator, tags.punctuation], color: "var(--color-fg-2)" },
]);

class MaskWidget extends WidgetType {
  toDOM() {
    const span = document.createElement("span");
    span.className = "inline select-none tracking-widest text-muted/85";
    span.textContent = "••••••••";
    return span;
  }
}

function buildMaskDecorations(view: EditorView): DecorationSet {
  const builder = new RangeSetBuilder<Decoration>();
  const activeLine = view.state.doc.lineAt(view.state.selection.main.head).number;
  const processedLines = new Set<number>();

  for (const { from, to } of view.visibleRanges) {
    let pos = from;
    while (pos <= to) {
      const line = view.state.doc.lineAt(pos);
      if (!processedLines.has(line.number)) {
        processedLines.add(line.number);
        if (line.number !== activeLine) {
          const match = line.text.match(/^(\s*(?:export\s+)?[A-Za-z_][A-Za-z0-9_.-]*\s*=\s*)(.+)$/);
          const prefix = match?.[1];
          const value = match?.[2];
          if (prefix && value && value.trim().length > 0) {
            const valueStart = line.from + prefix.length;
            if (valueStart < line.to) {
              builder.add(valueStart, line.to, Decoration.replace({ widget: new MaskWidget() }));
            }
          }
        }
      }
      if (line.to >= to) break;
      pos = line.to + 1;
    }
  }

  return builder.finish();
}

export const maskValuesPlugin = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet;
    constructor(view: EditorView) {
      this.decorations = buildMaskDecorations(view);
    }
    update(update: ViewUpdate) {
      if (update.docChanged || update.selectionSet || update.viewportChanged) {
        this.decorations = buildMaskDecorations(update.view);
      }
    }
  },
  {
    decorations: (instance) => instance.decorations,
  },
);

export const theme = EditorView.theme({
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
    padding: "0",
    caretColor: "var(--color-fg)",
  },
  ".cm-line": {
    padding: "0 1rem 0 0.75rem",
  },
  ".cm-widgetBuffer": {
    display: "inline !important",
    verticalAlign: "text-top",
  },
  ".cm-placeholder": {
    color: "var(--color-faint)",
    fontStyle: "italic",
    verticalAlign: "top",
  },
  ".cm-gutters": {
    minHeight: "100%",
    padding: "0",
    backgroundColor: "var(--color-surface-2)",
    borderRight: "1px solid var(--color-border)",
    color: "var(--color-muted)",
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
