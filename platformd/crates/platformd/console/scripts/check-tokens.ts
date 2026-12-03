import { readFileSync } from "node:fs";

const CONSOLE = new URL("..", import.meta.url).pathname;
const design = readFileSync(`${CONSOLE}/../../../../docs/DESIGN.md`, "utf8");
const theme = readFileSync(`${CONSOLE}/src/styles/theme.css`, "utf8");

function fromDesign(): Map<string, string> {
  const block = design.split(/^---$/m)[1] ?? "";
  const colors = block.slice(block.indexOf("colors:"));
  const found = new Map<string, string>();
  for (const line of colors.split("\n")) {
    const match = /^\s{2}([a-z0-9-]+):\s*"([^"]+)"\s*$/.exec(line);
    if (match?.[1] && match[2]) found.set(match[1], match[2]);
  }
  return found;
}

function fromTheme(): Map<string, string> {
  const found = new Map<string, string>();
  const blocks = [
    ...theme.matchAll(/@theme\s*\{([^}]*)\}/g),
    ...theme.matchAll(/html\[data-theme="light"\]\s*\{([^}]*)\}/g),
  ];
  for (const [index, match] of blocks.entries()) {
    const light = index >= (theme.match(/@theme\s*\{/g) ?? []).length;
    for (const [, name, value] of (match[1] ?? "").matchAll(/--color-([a-z0-9-]+):\s*([^;]+);/g)) {
      if (!name || !value) continue;
      found.set(light ? name : `${name}-dark`, value.trim());
    }
  }
  return found;
}

const IGNORED: Record<string, true> = {
  scrim: true, radius: true, "radius-sm": true, "radius-xs": true,
  round: true, shadow: true, "shadow-pop": true, ease: true,
  font: true, mono: true,
};

const designColors = fromDesign();
const themeColors = fromTheme();
const problems: string[] = [];

for (const [name, value] of designColors) {
  const painted = themeColors.get(name);
  if (painted === undefined) {
    if (IGNORED[name.replace(/-dark$/, "")]) continue;
    problems.push(`DESIGN.md names ${name} but theme.css never sets it`);
  } else if (normalize(painted) !== normalize(value)) {
    problems.push(`${name}: DESIGN.md ${value} vs theme.css ${painted}`);
  }
}

for (const [name, value] of themeColors) {
  const bare = name.replace(/-dark$/, "");
  if (!designColors.has(name) && !designColors.has(bare) && !IGNORED[bare]) {
    problems.push(`theme.css sets ${name} (${value}) but DESIGN.md does not name it`);
  }
}

function normalize(value: string): string {
  return value.toLowerCase().replace(/\s+/g, "").replace(/0\./g, ".");
}

if (problems.length > 0) {
  console.error("DESIGN.md and theme.css disagree:");
  for (const problem of problems) console.error(`  ${problem}`);
  process.exit(1);
}

console.log(`tokens: ${designColors.size} colours agree in both themes`);
