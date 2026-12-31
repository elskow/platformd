import {
  applySgrParams,
  blankRow,
  EMPTY_STYLE,
  type VtCell,
  type VtSnapshot,
  type VtSpan,
  type VtStyle,
} from "./vt-style";
import { buildSnapshotWindow } from "./vt-snapshot";
import {
  deleteGridLines,
  deleteRowChars,
  eraseDisplayInGrid,
  eraseLineInGrid,
  insertGridLines,
  insertRowChars,
  resizeGrid,
} from "./vt-grid";

export type { VtSnapshot, VtSpan, VtStyle };

type ParserState =
  | "ground"
  | "esc"
  | "charset"
  | "csi"
  | "osc"
  | "osc_esc"
  | "string"
  | "string_esc";

interface SavedCursor {
  x: number;
  y: number;
  style: VtStyle;
}

export class VtEmulator {
  cols: number;
  rows: number;
  private maxScrollback: number;
  private scrollback: VtCell[][] = [];
  private mainGrid: VtCell[][];
  private altGrid: VtCell[][];
  private altScreen = false;
  private cursorX = 0;
  private cursorY = 0;
  private cursorVisible = true;
  private savedMain: SavedCursor = { x: 0, y: 0, style: EMPTY_STYLE };
  private savedAlt: SavedCursor = { x: 0, y: 0, style: EMPTY_STYLE };
  private scrollTop = 0;
  private scrollBottom: number;
  private style: VtStyle = EMPTY_STYLE;
  private bracketedPaste = false;
  private state: ParserState = "ground";
  private csiBuf = "";
  private wrapPending = false;

  constructor(cols = 80, rows = 24, maxScrollback = 1000) {
    this.cols = Math.max(20, cols);
    this.rows = Math.max(5, rows);
    this.maxScrollback = maxScrollback;
    this.mainGrid = Array.from({ length: this.rows }, () => blankRow(this.cols));
    this.altGrid = Array.from({ length: this.rows }, () => blankRow(this.cols));
    this.scrollBottom = this.rows - 1;
  }

  private get grid(): VtCell[][] {
    return this.altScreen ? this.altGrid : this.mainGrid;
  }

  clear(): void {
    this.scrollback = [];
    this.mainGrid = Array.from({ length: this.rows }, () => blankRow(this.cols));
    this.altGrid = Array.from({ length: this.rows }, () => blankRow(this.cols));
    this.cursorX = 0;
    this.cursorY = 0;
    this.wrapPending = false;
  }

  resize(cols: number, rows: number): void {
    const nextCols = Math.max(20, cols);
    const nextRows = Math.max(5, rows);
    if (nextCols === this.cols && nextRows === this.rows) return;
    this.mainGrid = resizeGrid(this.mainGrid, nextCols, nextRows);
    this.altGrid = resizeGrid(this.altGrid, nextCols, nextRows);
    this.cols = nextCols;
    this.rows = nextRows;
    this.scrollTop = 0;
    this.scrollBottom = nextRows - 1;
    this.cursorX = Math.min(this.cursorX, nextCols - 1);
    this.cursorY = Math.min(this.cursorY, nextRows - 1);
    this.wrapPending = false;
  }

  write(text: string): void {
    for (const ch of text) {
      const code = ch.codePointAt(0) ?? 0;
      if (this.state === "ground") {
        this.handleGround(code, ch);
      } else if (this.state === "esc") {
        this.handleEsc(ch);
      } else if (this.state === "charset") {
        this.state = "ground";
      } else if (this.state === "csi") {
        this.handleCsi(ch);
      } else if (this.state === "osc") {
        if (code === 0x07) this.state = "ground";
        else if (code === 0x1b) this.state = "osc_esc";
      } else if (this.state === "osc_esc") {
        this.state = ch === "\\" ? "ground" : "osc";
      } else if (this.state === "string") {
        if (code === 0x1b) this.state = "string_esc";
      } else if (this.state === "string_esc") {
        this.state = ch === "\\" ? "ground" : "string";
      }
    }
  }

  private handleGround(code: number, ch: string): void {
    if (code === 0x1b) {
      this.state = "esc";
      return;
    }
    if (code === 0x0d) {
      this.cursorX = 0;
      this.wrapPending = false;
      return;
    }
    if (code === 0x0a || code === 0x0b || code === 0x0c) {
      this.lineFeed();
      return;
    }
    if (code === 0x08) {
      this.wrapPending = false;
      if (this.cursorX > 0) this.cursorX -= 1;
      return;
    }
    if (code === 0x09) {
      this.wrapPending = false;
      this.cursorX = Math.min(this.cols - 1, (Math.floor(this.cursorX / 8) + 1) * 8);
      return;
    }
    if (code < 0x20 || code === 0x7f) return;

    if (this.wrapPending) {
      this.cursorX = 0;
      this.lineFeed();
    }
    const row = this.grid[this.cursorY];
    if (row) {
      row[this.cursorX] = { ch, style: this.style };
    }
    if (this.cursorX + 1 >= this.cols) {
      this.wrapPending = true;
    } else {
      this.cursorX += 1;
    }
  }

  private handleEsc(ch: string): void {
    if (ch === "[") {
      this.csiBuf = "";
      this.state = "csi";
    } else if (ch === "]") {
      this.state = "osc";
    } else if (ch === "(" || ch === ")" || ch === "*" || ch === "+") {
      this.state = "charset";
    } else if (ch === "P" || ch === "X" || ch === "^" || ch === "_") {
      this.state = "string";
    } else if (ch === "7") {
      this.saveCursor();
      this.state = "ground";
    } else if (ch === "8") {
      this.restoreCursor();
      this.state = "ground";
    } else if (ch === "M") {
      this.reverseIndex();
      this.state = "ground";
    } else if (ch === "c") {
      this.clear();
      this.style = EMPTY_STYLE;
      this.state = "ground";
    } else {
      this.state = "ground";
    }
  }

  private handleCsi(ch: string): void {
    const code = ch.codePointAt(0) ?? 0;
    if (code >= 0x40 && code <= 0x7e) {
      this.dispatchCsi(this.csiBuf, ch);
      this.state = "ground";
      return;
    }
    if (this.csiBuf.length < 64) {
      this.csiBuf += ch;
    }
  }

  private clampLines(count: number): number {
    return Math.max(1, Math.min(count, this.rows));
  }

  private clampCols(count: number): number {
    return Math.max(1, Math.min(count, this.cols));
  }

  private dispatchCsi(raw: string, final: string): void {
    const isPrivate = raw.startsWith("?");
    const cleaned = isPrivate ? raw.slice(1) : raw;
    const nums = cleaned.length === 0 ? [] : cleaned.split(";").map((p) => (p === "" ? 0 : Number.parseInt(p, 10) || 0));
    const p1 = (fallback: number) => (nums[0] ? nums[0] : fallback);
    const p2 = (fallback: number) => (nums[1] ? nums[1] : fallback);

    if (isPrivate) {
      if (final === "h" || final === "l") {
        const enable = final === "h";
        for (const mode of nums) {
          if (mode === 25) this.cursorVisible = enable;
          else if (mode === 2004) this.bracketedPaste = enable;
          else if (mode === 1049 || mode === 1047 || mode === 47) this.setAltScreen(enable);
        }
      }
      return;
    }

    const lines = this.clampLines(p1(1));
    const cols = this.clampCols(p1(1));
    switch (final) {
      case "A": this.cursorY = Math.max(0, this.cursorY - lines); this.wrapPending = false; break;
      case "B": this.cursorY = Math.min(this.rows - 1, this.cursorY + lines); this.wrapPending = false; break;
      case "C": this.cursorX = Math.min(this.cols - 1, this.cursorX + cols); this.wrapPending = false; break;
      case "D": this.cursorX = Math.max(0, this.cursorX - cols); this.wrapPending = false; break;
      case "E": this.cursorY = Math.min(this.rows - 1, this.cursorY + lines); this.cursorX = 0; this.wrapPending = false; break;
      case "F": this.cursorY = Math.max(0, this.cursorY - lines); this.cursorX = 0; this.wrapPending = false; break;
      case "G": this.cursorX = cols - 1; this.wrapPending = false; break;
      case "d": this.cursorY = lines - 1; this.wrapPending = false; break;
      case "H":
      case "f":
        this.cursorY = lines - 1;
        this.cursorX = Math.min(this.cols, Math.max(1, p2(1))) - 1;
        this.wrapPending = false;
        break;
      case "J": this.eraseDisplay(nums[0] ?? 0); break;
      case "K": this.eraseLine(nums[0] ?? 0); break;
      case "L": this.insertLines(lines); break;
      case "M": this.deleteLines(lines); break;
      case "P": this.deleteChars(cols); break;
      case "@": this.insertChars(cols); break;
      case "S": this.scrollUp(lines, false); break;
      case "T": this.scrollDown(lines); break;
      case "r":
        this.scrollTop = lines - 1;
        this.scrollBottom = Math.max(
          this.scrollTop,
          Math.min(this.rows, Math.max(1, p2(this.rows))) - 1,
        );
        this.cursorX = 0;
        this.cursorY = 0;
        break;
      case "s": this.saveCursor(); break;
      case "u": this.restoreCursor(); break;
      case "m": this.style = applySgrParams(this.style, nums.length === 0 ? [0] : nums); break;
      default: break;
    }
  }

  private setAltScreen(enable: boolean): void {
    if (enable === this.altScreen) return;
    if (enable) {
      this.saveCursor();
      this.altScreen = true;
      this.altGrid = Array.from({ length: this.rows }, () => blankRow(this.cols));
      this.cursorX = 0;
      this.cursorY = 0;
    } else {
      this.altScreen = false;
      this.restoreCursor();
    }
    this.wrapPending = false;
  }

  private saveCursor(): void {
    const snap = { x: this.cursorX, y: this.cursorY, style: this.style };
    if (this.altScreen) this.savedAlt = snap;
    else this.savedMain = snap;
  }

  private restoreCursor(): void {
    const snap = this.altScreen ? this.savedAlt : this.savedMain;
    this.cursorX = Math.min(snap.x, this.cols - 1);
    this.cursorY = Math.min(snap.y, this.rows - 1);
    this.style = snap.style;
  }

  private lineFeed(): void {
    this.wrapPending = false;
    if (this.cursorY === this.scrollBottom) {
      this.scrollUp(1, !this.altScreen && this.scrollTop === 0);
    } else if (this.cursorY < this.rows - 1) {
      this.cursorY += 1;
    }
  }

  private reverseIndex(): void {
    if (this.cursorY === this.scrollTop) this.scrollDown(1);
    else if (this.cursorY > 0) this.cursorY -= 1;
  }

  private scrollUp(count: number, keepHistory: boolean): void {
    const grid = this.grid;
    const limit = this.clampLines(count);
    for (let i = 0; i < limit; i += 1) {
      const removed = grid.splice(this.scrollTop, 1)[0];
      if (keepHistory && removed) {
        this.scrollback.push(removed);
        if (this.scrollback.length > this.maxScrollback) this.scrollback.shift();
      }
      grid.splice(this.scrollBottom, 0, blankRow(this.cols));
    }
  }

  private scrollDown(count: number): void {
    const grid = this.grid;
    const limit = this.clampLines(count);
    for (let i = 0; i < limit; i += 1) {
      grid.splice(this.scrollBottom, 1);
      grid.splice(this.scrollTop, 0, blankRow(this.cols));
    }
  }

  private eraseDisplay(mode: number): void {
    if (mode === 3 && !this.altScreen) this.scrollback = [];
    eraseDisplayInGrid(this.grid, this.rows, this.cols, mode, this.cursorX, this.cursorY);
  }

  private eraseLine(mode: number): void {
    eraseLineInGrid(this.grid, this.cursorY, mode, this.cursorX, this.cols);
  }

  private insertLines(count: number): void {
    if (this.cursorY < this.scrollTop || this.cursorY > this.scrollBottom) return;
    insertGridLines(this.grid, this.cols, this.cursorY, this.scrollBottom, this.clampLines(count));
  }

  private deleteLines(count: number): void {
    if (this.cursorY < this.scrollTop || this.cursorY > this.scrollBottom) return;
    deleteGridLines(this.grid, this.cols, this.cursorY, this.scrollBottom, this.clampLines(count));
  }

  private deleteChars(count: number): void {
    const row = this.grid[this.cursorY];
    if (!row) return;
    deleteRowChars(row, this.cursorX, this.cols, this.clampCols(count));
  }

  private insertChars(count: number): void {
    const row = this.grid[this.cursorY];
    if (!row) return;
    insertRowChars(row, this.cursorX, this.clampCols(count));
  }

  lineCount(): number {
    return this.altScreen ? this.rows : this.scrollback.length + this.rows;
  }

  inAltScreen(): boolean {
    return this.altScreen;
  }

  bracketedPasteEnabled(): boolean {
    return this.bracketedPaste;
  }

  snapshotWindow(startLine: number, count: number): VtSnapshot {
    return buildSnapshotWindow(
      {
        cols: this.cols,
        rows: this.rows,
        cursorX: this.cursorX,
        cursorY: this.cursorY,
        cursorVisible: this.cursorVisible,
        altScreen: this.altScreen,
        bracketedPaste: this.bracketedPaste,
        scrollback: this.scrollback,
        mainGrid: this.mainGrid,
        altGrid: this.altGrid,
      },
      startLine,
      count,
    );
  }

  snapshot(): VtSnapshot {
    return this.snapshotWindow(0, this.lineCount());
  }
}
