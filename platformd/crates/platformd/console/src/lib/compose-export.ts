import type { MemberForm } from "@/routes/member-form";

function stripPrefix(name: string, deployment: string): string {
  const prefix = deployment ? `${deployment}-` : "";
  if (prefix && name.startsWith(prefix) && name.length > prefix.length) {
    return name.slice(prefix.length);
  }
  return name;
}

export function membersToComposeYaml(
  deployment: string,
  members: MemberForm[],
  dnsSuffix: string,
): string {
  const filled = members.filter((m) => m.name.trim().length > 0);
  if (filled.length === 0) return "";

  const lines: string[] = [];
  if (deployment.trim()) {
    lines.push(`name: ${deployment.trim()}`);
  }
  lines.push("services:");

  const namedVolumes = new Set<string>();

  for (const m of filled) {
    const key = stripPrefix(m.name.trim(), deployment.trim());
    lines.push(`  ${key}:`);
    if (m.image.trim()) {
      lines.push(`    image: ${m.image.trim()}`);
    }
    if (m.command.trim()) {
      lines.push(`    command: ${JSON.stringify(m.command.trim())}`);
    }
    if (m.kind === "web" && m.port.trim()) {
      const managed = Number(m.port.trim());
      const target = m.target_port.trim() || (Number.isInteger(managed) ? String(managed + 1000) : "8080");
      lines.push("    ports:");
      lines.push(`      - "${m.port.trim()}:${target}"`);
    } else if (m.port.trim()) {
      lines.push("    expose:");
      lines.push(`      - "${m.port.trim()}"`);
    }
    const links = m.links
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean)
      .map((s) => stripPrefix(s, deployment.trim()));
    if (links.length > 0) {
      lines.push("    depends_on:");
      for (const link of links) {
        lines.push(`      - ${link}`);
      }
    }
    const envLines = m.env_text
      .split("\n")
      .map((s) => s.trim())
      .filter((s) => s && !s.startsWith("#") && s.includes("="));
    if (envLines.length > 0) {
      lines.push("    environment:");
      for (const line of envLines) {
        lines.push(`      - ${JSON.stringify(line)}`);
      }
    }
    if (m.volumes.length > 0) {
      lines.push("    volumes:");
      for (const v of m.volumes) {
        if (!v.name.trim() || !v.path.trim()) continue;
        namedVolumes.add(v.name.trim());
        lines.push(`      - ${v.name.trim()}:${v.path.trim()}`);
      }
    }
    if (m.kind === "web") {
      if (!m.expose_route) {
        lines.push("    labels:");
        lines.push("      - platformd.expose=false");
      } else if (m.route_host.trim()) {
        lines.push("    labels:");
        lines.push(`      - platformd.host=${m.route_host.trim()}`);
      } else if (dnsSuffix) {
        lines.push("    labels:");
        lines.push(`      - platformd.host=${m.name.trim()}.${dnsSuffix}`);
      }
    }
    if (m.kind === "job") {
      lines.push('    restart: "no"');
    }
    lines.push("");
  }

  if (namedVolumes.size > 0) {
    lines.push("volumes:");
    for (const v of namedVolumes) {
      lines.push(`  ${v}:`);
    }
  }

  return `${lines.join("\n").trimEnd()}\n`;
}
