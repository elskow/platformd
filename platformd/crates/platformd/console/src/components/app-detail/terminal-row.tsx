import type { CSSProperties, ReactNode } from "react";

import type { VtSpan } from "@/lib/vt-emulator";

function spanStyle(span: VtSpan): CSSProperties {
  const s = span.style;
  const fg = s.inverse ? s.bg ?? "#0d0d0c" : s.fg;
  const bg = s.inverse ? s.fg ?? "#ecebe6" : s.bg;
  return {
    color: fg,
    backgroundColor: bg,
    fontWeight: s.bold ? 600 : undefined,
    opacity: s.dim ? 0.65 : undefined,
    fontStyle: s.italic ? "italic" : undefined,
    textDecoration: s.underline ? "underline" : undefined,
  };
}

function cursorStyle(span: VtSpan): CSSProperties {
  return {
    ...spanStyle(span),
    color: "#0d0d0c",
    backgroundColor: "#ecebe6",
  };
}

export function TerminalRow({
  row,
  cursorCol,
  rowHeight,
}: {
  row: VtSpan[];
  cursorCol: number | null;
  rowHeight?: number;
}) {
  const rowStyle = rowHeight && rowHeight > 0 ? { height: rowHeight } : undefined;
  if (cursorCol === null) {
    return (
      <div className="min-h-[1.45em]" style={rowStyle}>
        {row.map((span, idx) => (
          <span key={idx} style={spanStyle(span)}>
            {span.text}
          </span>
        ))}
      </div>
    );
  }

  const parts: ReactNode[] = [];
  let col = 0;
  let key = 0;
  row.forEach((span) => {
    let chunk = "";
    const flush = () => {
      if (!chunk) return;
      parts.push(
        <span key={key++} style={spanStyle(span)}>
          {chunk}
        </span>,
      );
      chunk = "";
    };
    for (const ch of span.text) {
      if (col === cursorCol) {
        flush();
        parts.push(
          <span key={key++} style={cursorStyle(span)}>
            {ch}
          </span>,
        );
      } else {
        chunk += ch;
      }
      col += 1;
    }
    flush();
  });
  if (cursorCol >= col) {
    parts.push(
      <span key="cursor-pad" className="bg-[#ecebe6] text-[#0d0d0c]">
        {" "}
      </span>,
    );
  }
  return (
    <div className="min-h-[1.45em]" style={rowStyle}>
      {parts}
    </div>
  );
}
