export interface VtStyle {
  fg?: string;
  bg?: string;
  bold?: boolean;
  dim?: boolean;
  italic?: boolean;
  underline?: boolean;
  inverse?: boolean;
}

export interface VtSpan {
  text: string;
  style: VtStyle;
}

export interface VtSnapshot {
  lines: VtSpan[][];
  startLine: number;
  totalLines: number;
  cursorX: number;
  cursorY: number;
  cursorVisible: boolean;
  cols: number;
  rows: number;
  inAltScreen: boolean;
  bracketedPaste: boolean;
}

export interface VtCell {
  ch: string;
  style: VtStyle;
}

export const EMPTY_STYLE: VtStyle = Object.freeze({});
const BLANK_CELL: VtCell = Object.freeze({ ch: " ", style: EMPTY_STYLE });

export const ANSI_16 = [
  "#1c1c1b", "#e06c75", "#7fd18b", "#e5c07b", "#61afef", "#c678dd", "#56b6c2", "#d8d6cf",
  "#5c5a54", "#f08c95", "#9be2a5", "#f0d394", "#82c4f8", "#d79ae9", "#7fd0da", "#f5f4f0",
];

export function color256(index: number): string {
  if (index < 16) return ANSI_16[index] ?? "#ecebe6";
  if (index < 232) {
    const n = index - 16;
    const r = Math.floor(n / 36);
    const g = Math.floor((n % 36) / 6);
    const b = n % 6;
    const ch = (v: number) => (v === 0 ? 0 : 55 + v * 40);
    return `rgb(${ch(r)},${ch(g)},${ch(b)})`;
  }
  const gray = 8 + (index - 232) * 10;
  return `rgb(${gray},${gray},${gray})`;
}

export function sameStyle(a: VtStyle, b: VtStyle): boolean {
  return (
    a.fg === b.fg &&
    a.bg === b.bg &&
    Boolean(a.bold) === Boolean(b.bold) &&
    Boolean(a.dim) === Boolean(b.dim) &&
    Boolean(a.italic) === Boolean(b.italic) &&
    Boolean(a.underline) === Boolean(b.underline) &&
    Boolean(a.inverse) === Boolean(b.inverse)
  );
}

export function blankCell(): VtCell {
  return BLANK_CELL;
}

export function blankRow(cols: number): VtCell[] {
  return Array.from({ length: cols }, () => BLANK_CELL);
}

export function applySgrParams(current: VtStyle, params: number[]): VtStyle {
  let style: VtStyle = { ...current };
  for (let i = 0; i < params.length; i += 1) {
    const code = params[i] ?? 0;
    if (code === 0) style = {};
    else if (code === 1) style.bold = true;
    else if (code === 2) style.dim = true;
    else if (code === 3) style.italic = true;
    else if (code === 4) style.underline = true;
    else if (code === 7) style.inverse = true;
    else if (code === 22) { delete style.bold; delete style.dim; }
    else if (code === 23) delete style.italic;
    else if (code === 24) delete style.underline;
    else if (code === 27) delete style.inverse;
    else if (code >= 30 && code <= 37) style.fg = ANSI_16[code - 30];
    else if (code === 39) delete style.fg;
    else if (code >= 40 && code <= 47) style.bg = ANSI_16[code - 40];
    else if (code === 49) delete style.bg;
    else if (code >= 90 && code <= 97) style.fg = ANSI_16[code - 90 + 8];
    else if (code >= 100 && code <= 107) style.bg = ANSI_16[code - 100 + 8];
    else if ((code === 38 || code === 48) && params[i + 1] === 5) {
      const idx = Math.max(0, Math.min(255, params[i + 2] ?? 0));
      if (code === 38) style.fg = color256(idx);
      else style.bg = color256(idx);
      i += 2;
    } else if ((code === 38 || code === 48) && params[i + 1] === 2) {
      const r = params[i + 2] ?? 0;
      const g = params[i + 3] ?? 0;
      const b = params[i + 4] ?? 0;
      if (code === 38) style.fg = `rgb(${r},${g},${b})`;
      else style.bg = `rgb(${r},${g},${b})`;
      i += 4;
    }
  }
  return style;
}
