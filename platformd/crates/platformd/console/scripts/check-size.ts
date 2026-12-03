import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";

const ROOT = new URL("../src", import.meta.url).pathname;
const LIMIT = 400;

function files(dir: string): string[] {
  return readdirSync(dir).flatMap((entry) => {
    const path = join(dir, entry);
    return statSync(path).isDirectory() ? files(path) : [path];
  });
}

const offenders = files(ROOT)
  .filter((path) => path.endsWith(".ts") || path.endsWith(".tsx"))
  .map((path) => ({
    path: path.slice(ROOT.length + 1),
    lines: readFileSync(path, "utf8").split("\n").length,
  }))
  .filter((file) => file.lines > LIMIT);

if (offenders.length > 0) {
  console.error(`split these modules (limit ${LIMIT} lines):`);
  for (const file of offenders) console.error(`  ${file.path} (${file.lines})`);
  process.exit(1);
}

console.log(`console: ${files(ROOT).length} files, none over ${LIMIT} lines`);
