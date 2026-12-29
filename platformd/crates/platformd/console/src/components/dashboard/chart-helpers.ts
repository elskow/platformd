export type VerdictTone = "green" | "neutral" | "amber" | "red" | "blue";

export function memoryVerdict(percent: number): {
  label: string;
  tone: VerdictTone;
  strokeClass: string;
  fillColor: string;
} {
  if (!Number.isFinite(percent) || percent < 70) {
    return {
      label: "Comfortable",
      tone: "green",
      strokeClass: "stroke-fg-2",
      fillColor: "var(--color-fg)",
    };
  }
  if (percent < 80) {
    return {
      label: "Steady",
      tone: "neutral",
      strokeClass: "stroke-fg-2",
      fillColor: "var(--color-fg)",
    };
  }
  if (percent < 90) {
    return {
      label: "High",
      tone: "amber",
      strokeClass: "stroke-amber",
      fillColor: "var(--color-amber)",
    };
  }
  return {
    label: "Critical",
    tone: "red",
    strokeClass: "stroke-red",
    fillColor: "var(--color-red)",
  };
}

export function parseLeadingNumber(raw: string): number {
  const match = raw.replace(/,/g, "").match(/[\d.]+/);
  return match ? Number.parseFloat(match[0]) : 0;
}

export function trafficVerdict(
  requestsWindow: string,
  hasNginx: boolean,
): {
  label: string;
  tone: VerdictTone;
} {
  if (!hasNginx) return { label: "Offline", tone: "neutral" };
  const count = parseLeadingNumber(requestsWindow);
  if (count <= 0) return { label: "Idle", tone: "neutral" };
  if (count < 100) return { label: "Quiet", tone: "green" };
  if (count < 1000) return { label: "Steady", tone: "blue" };
  return { label: "Busy", tone: "amber" };
}

export function formatShortClock(unixSeconds: number): string {
  const date = new Date(unixSeconds * 1000);
  return date.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
}
