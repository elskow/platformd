import type { KeyboardEvent } from "react";

const BRACKET_START = "\x1b[200~";
const BRACKET_END = "\x1b[201~";
const MAX_PASTE_ESCAPED_BYTES = 16 * 1024 - 128;
const BRACKET_RESERVE = 64;

function escapedByteCost(ch: string): number {
  const code = ch.codePointAt(0) ?? 0;
  if (code === 0x22 || code === 0x5c) return 2;
  if (code < 0x20) return 6;
  if (code < 0x80) return 1;
  if (code < 0x800) return 2;
  if (code < 0x10000) {
    if (code >= 0xd800 && code <= 0xdfff) return 6;
    return 3;
  }
  return 4;
}

export function buildPasteChunks(text: string, bracketed: boolean): string[] {
  if (!text) return [];
  const budget = MAX_PASTE_ESCAPED_BYTES - (bracketed ? BRACKET_RESERVE : 0);
  const chunks: string[] = [];
  let current = "";
  let cost = 0;
  for (const ch of text) {
    const next = escapedByteCost(ch);
    if (current && cost + next > budget) {
      chunks.push(current);
      current = "";
      cost = 0;
    }
    current += ch;
    cost += next;
  }
  if (current) chunks.push(current);
  if (bracketed) {
    chunks[0] = `${BRACKET_START}${chunks[0]}`;
    chunks[chunks.length - 1] += BRACKET_END;
  }
  return chunks;
}

export function mapKeyToInput(event: KeyboardEvent<HTMLElement>): string | null {
  const key = event.key.toLowerCase();
  if ((event.ctrlKey || event.metaKey) && key === "v") return null;
  if (event.metaKey) return null;
  if (event.ctrlKey && !event.altKey) {
    if (key === "c") {
      const sel = typeof window !== "undefined" ? window.getSelection()?.toString() : "";
      if (sel) return null;
      return "\x03";
    }
    if (key.length === 1 && key >= "a" && key <= "z") {
      return String.fromCharCode(key.charCodeAt(0) - 96);
    }
    return null;
  }
  switch (event.key) {
    case "Enter": return "\r";
    case "Backspace": return "\x7f";
    case "Tab": return "\t";
    case "Escape": return "\x1b";
    case "ArrowUp": return "\x1b[A";
    case "ArrowDown": return "\x1b[B";
    case "ArrowRight": return "\x1b[C";
    case "ArrowLeft": return "\x1b[D";
    case "Home": return "\x1b[H";
    case "End": return "\x1b[F";
    case "Delete": return "\x1b[3~";
    case "PageUp": return "\x1b[5~";
    case "PageDown": return "\x1b[6~";
    default:
      return event.key.length === 1 && !event.altKey ? event.key : null;
  }
}
