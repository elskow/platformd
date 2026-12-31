import { blankCell, blankRow, type VtCell } from "./vt-style";

export function resizeGrid(old: VtCell[][], cols: number, rows: number): VtCell[][] {
  const out: VtCell[][] = [];
  for (let r = 0; r < rows; r += 1) {
    const src = old[r];
    if (!src) {
      out.push(blankRow(cols));
    } else if (src.length >= cols) {
      out.push(src.slice(0, cols));
    } else {
      out.push([...src, ...blankRow(cols - src.length)]);
    }
  }
  return out;
}

export function insertGridLines(
  grid: VtCell[][],
  cols: number,
  at: number,
  bottom: number,
  count: number,
): void {
  for (let i = 0; i < count; i += 1) {
    grid.splice(bottom, 1);
    grid.splice(at, 0, blankRow(cols));
  }
}

export function deleteGridLines(
  grid: VtCell[][],
  cols: number,
  at: number,
  bottom: number,
  count: number,
): void {
  for (let i = 0; i < count; i += 1) {
    grid.splice(at, 1);
    grid.splice(bottom, 0, blankRow(cols));
  }
}

export function deleteRowChars(
  row: VtCell[],
  at: number,
  cols: number,
  count: number,
): void {
  row.splice(at, count);
  while (row.length < cols) row.push(blankCell());
}

export function insertRowChars(
  row: VtCell[],
  at: number,
  count: number,
): void {
  for (let i = 0; i < count; i += 1) {
    row.splice(at, 0, blankCell());
    row.pop();
  }
}

export function eraseDisplayInGrid(
  grid: VtCell[][],
  rows: number,
  cols: number,
  mode: number,
  cursorX: number,
  cursorY: number,
): void {
  if (mode === 2 || mode === 3) {
    for (let r = 0; r < rows; r += 1) grid[r] = blankRow(cols);
  } else if (mode === 0) {
    eraseLineInGrid(grid, cursorY, 0, cursorX, cols);
    for (let r = cursorY + 1; r < rows; r += 1) grid[r] = blankRow(cols);
  } else if (mode === 1) {
    for (let r = 0; r < cursorY; r += 1) grid[r] = blankRow(cols);
    eraseLineInGrid(grid, cursorY, 1, cursorX, cols);
  }
}

export function eraseLineInGrid(
  grid: VtCell[][],
  rowIndex: number,
  mode: number,
  cursorX: number,
  cols: number,
): void {
  if (mode === 2) {
    grid[rowIndex] = blankRow(cols);
    return;
  }
  const row = grid[rowIndex];
  if (!row) return;
  const start = mode === 0 ? cursorX : 0;
  const end = mode === 0 ? cols - 1 : Math.min(cursorX, cols - 1);
  for (let c = start; c <= end && c < cols; c += 1) row[c] = blankCell();
}
