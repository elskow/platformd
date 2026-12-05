interface ParsedEnvEntry {
  key: string;
  line: number;
  duplicate: boolean;
}

interface EnvAnalysis {
  entries: ParsedEnvEntry[];
  invalidLine: number | null;
  duplicateCount: number;
}

export function analyzeEnvContent(content: string): EnvAnalysis {
  const entries: ParsedEnvEntry[] = [];
  const seenKeys = new Set<string>();
  let invalidLine: number | null = null;
  let duplicateCount = 0;

  const lines = content.split("\n");
  for (const [index, rawLine] of lines.entries()) {
    const trimmed = rawLine.trim();
    if (!trimmed || trimmed.startsWith("#")) continue;

    const match = trimmed.match(/^(?:export\s+)?([A-Za-z_][A-Za-z0-9_.-]*)\s*=/);
    if (!match) {
      if (invalidLine === null) invalidLine = index + 1;
      continue;
    }

    const key = match[1];
    if (!key) continue;
    const duplicate = seenKeys.has(key);
    if (duplicate) duplicateCount += 1;
    seenKeys.add(key);

    entries.push({ key, line: index + 1, duplicate });
  }

  return { entries, invalidLine, duplicateCount };
}
