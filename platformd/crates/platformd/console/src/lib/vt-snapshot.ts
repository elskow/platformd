import {
  sameStyle,
  type VtCell,
  type VtSnapshot,
  type VtSpan,
} from "./vt-style";

export interface SnapshotSource {
  cols: number;
  rows: number;
  cursorX: number;
  cursorY: number;
  cursorVisible: boolean;
  altScreen: boolean;
  bracketedPaste: boolean;
  scrollback: VtCell[][];
  mainGrid: VtCell[][];
  altGrid: VtCell[][];
}

function rowToSpans(row: VtCell[]): VtSpan[] {
  const spans: VtSpan[] = [];
  for (const cell of row) {
    const prev = spans[spans.length - 1];
    if (prev && sameStyle(prev.style, cell.style)) {
      prev.text += cell.ch;
    } else {
      spans.push({ text: cell.ch, style: cell.style });
    }
  }
  return spans;
}

export function buildSnapshotWindow(
  source: SnapshotSource,
  startLine: number,
  count: number,
): VtSnapshot {
  const totalLines = source.altScreen
    ? source.rows
    : source.scrollback.length + source.rows;
  const maxStart = Math.max(0, totalLines - 1);
  const start = Math.max(0, Math.min(Math.floor(startLine), maxStart));
  const wanted = Math.max(0, Math.floor(count));
  const end = Math.min(totalLines, start + wanted);
  const lines: VtSpan[][] = [];
  for (let index = start; index < end; index += 1) {
    const row = source.altScreen
      ? source.altGrid[index]
      : index < source.scrollback.length
        ? source.scrollback[index]
        : source.mainGrid[index - source.scrollback.length];
    lines.push(row ? rowToSpans(row) : []);
  }
  const baseY = source.altScreen ? 0 : source.scrollback.length;
  return {
    lines,
    startLine: start,
    totalLines,
    cursorX: source.cursorX,
    cursorY: baseY + source.cursorY,
    cursorVisible: source.cursorVisible,
    cols: source.cols,
    rows: source.rows,
    inAltScreen: source.altScreen,
    bracketedPaste: source.bracketedPaste,
  };
}
