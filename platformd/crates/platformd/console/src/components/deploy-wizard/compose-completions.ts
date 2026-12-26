import type { Completion, CompletionContext, CompletionResult } from "@codemirror/autocomplete";

const MANAGED_START = 8100;
const MANAGED_END = 8199;

export function portsUsedInYaml(yaml: string): Set<number> {
  const used = new Set<number>();
  const regex = /^\s*-\s*["']?(?:\d+\.\d+\.\d+\.\d+:)?(\d{4}):\d+/gm;
  let match: RegExpExecArray | null;
  while ((match = regex.exec(yaml)) !== null) {
    const port = Number(match[1]);
    if (port >= MANAGED_START && port <= MANAGED_END) {
      used.add(port);
    }
  }
  return used;
}

export function nextFreeManagedPorts(
  fleetUsedPorts: number[],
  yamlText: string,
  count = 6,
): number[] {
  const taken = new Set<number>(fleetUsedPorts);
  for (const p of portsUsedInYaml(yamlText)) {
    taken.add(p);
  }
  const free: number[] = [];
  for (let p = MANAGED_START; p <= MANAGED_END && free.length < count; p += 1) {
    if (!taken.has(p)) {
      free.push(p);
    }
  }
  return free;
}

function currentSectionKey(docText: string, lineNumber: number): string | null {
  const lines = docText.split("\n");
  const currentLine = lines[lineNumber - 1] ?? "";
  const currentIndent = currentLine.search(/\S|$/);

  for (let i = lineNumber - 2; i >= 0; i -= 1) {
    const line = lines[i] ?? "";
    const trimmed = line.trim();
    if (!trimmed || trimmed.startsWith("#")) continue;
    const indent = line.search(/\S/);
    if (indent < currentIndent) {
      const match = trimmed.match(/^([a-zA-Z0-9._-]+):/);
      if (match) return match[1] ?? null;
    }
  }
  return null;
}

function currentServiceName(docText: string, lineNumber: number): string {
  const lines = docText.split("\n");
  let inServices = false;
  let svcIndent: number | null = null;
  let lastSvc = "app";

  for (let i = 0; i < Math.min(lineNumber, lines.length); i += 1) {
    const line = lines[i] ?? "";
    const trimmed = line.trim();
    if (!trimmed || trimmed.startsWith("#")) continue;
    const indent = line.search(/\S/);
    if (indent === 0) {
      inServices = /^services:\s*(#.*)?$/.test(trimmed);
      svcIndent = null;
      continue;
    }
    if (!inServices) continue;
    const match = trimmed.match(/^([a-zA-Z0-9._-]+):\s*(#.*)?$/);
    if (match) {
      if (svcIndent === null) svcIndent = indent;
      if (indent === svcIndent) {
        lastSvc = match[1] ?? "app";
      }
    }
  }
  return lastSvc;
}

const SERVICE_KEYS: Completion[] = [
  { label: "image:", type: "property", detail: "pre-built container image" },
  { label: "ports:", type: "property", detail: "expose as web app (8100-8199)" },
  { label: "command:", type: "property", detail: "override container command" },
  { label: "environment:", type: "property", detail: "env vars (saved to Secrets)" },
  { label: "depends_on:", type: "property", detail: "link startup order & readiness" },
  { label: "volumes:", type: "property", detail: "named persistent volumes" },
  { label: "expose:", type: "property", detail: "internal service port" },
  { label: "healthcheck:", type: "property", detail: "HTTP health path check" },
  { label: "deploy:", type: "property", detail: "memory and CPU limits" },
  { label: "labels:", type: "property", detail: "platformd.host / platformd.expose" },
  { label: "restart:", type: "property", detail: "use 'no' for job workloads" },
  { label: "x-platformd:", type: "property", detail: "domain & expose options" },
];

export function createComposeCompletionSource(
  getUsedPorts: () => number[],
  getDnsSuffix: () => string,
  getDeployment: () => string,
) {
  return (context: CompletionContext): CompletionResult | null => {
    const line = context.state.doc.lineAt(context.pos);
    const before = line.text.slice(0, context.pos - line.from);
    const docText = context.state.doc.toString();
    const section = currentSectionKey(docText, line.number);

    if (section === "ports") {
      const word = context.matchBefore(/[\w"':.-]*/);
      if (!word && !context.explicit) return null;
      const free = nextFreeManagedPorts(getUsedPorts(), docText, 4);
      const options: Completion[] = [];
      for (const port of free) {
        for (const containerPort of [80, 3000, 8080, 5000]) {
          options.push({
            label: `"${port}:${containerPort}"`,
            type: "constant",
            detail: `free managed port ${port} -> :${containerPort}`,
            boost: containerPort === 3000 || containerPort === 80 ? 2 : 1,
          });
        }
      }
      return {
        from: word ? word.from : context.pos,
        options,
        validFor: /^[\w"':.-]*$/,
      };
    }

    if (section === "labels" || section === "x-platformd") {
      const word = context.matchBefore(/[\w.=:-]*/);
      if (!word && !context.explicit) return null;
      const svc = currentServiceName(docText, line.number);
      const deploy = getDeployment().trim();
      const suffix = getDnsSuffix().trim();
      const appSlug = deploy && !svc.startsWith(`${deploy}-`) ? `${deploy}-${svc}` : svc;
      const hostSuggestion = suffix ? `${appSlug}.${suffix}` : `${appSlug}.example.com`;
      const isExt = section === "x-platformd";

      const options: Completion[] = isExt
        ? [
            { label: `host: ${hostSuggestion}`, type: "property", detail: "custom public HTTPS domain" },
            { label: "expose: false", type: "property", detail: "keep internal only" },
            { label: "expose: true", type: "property", detail: "publish public route" },
          ]
        : [
            { label: `platformd.host=${hostSuggestion}`, type: "property", detail: "custom public HTTPS domain" },
            { label: "platformd.expose=false", type: "property", detail: "keep internal only" },
            { label: "platformd.expose=true", type: "property", detail: "publish public route" },
          ];

      return {
        from: word ? word.from : context.pos,
        options,
      };
    }

    if (before.trimStart() === "" && !context.explicit) return null;

    const word = context.matchBefore(/[a-zA-Z_-]*/);
    if (!word && !context.explicit) return null;
    const indent = line.text.search(/\S|$/);
    if (indent >= 4) {
      return {
        from: word ? word.from : context.pos,
        options: SERVICE_KEYS,
        validFor: /^[a-zA-Z_-]*$/,
      };
    }

    return null;
  };
}
