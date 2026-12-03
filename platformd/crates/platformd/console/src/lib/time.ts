export function timeAgo(at: number): string {
  const age = Math.max(0, Math.floor(Date.now() / 1000) - at);
  if (age < 60) return `${age}s ago`;
  if (age < 3600) return `${Math.floor(age / 60)}m ago`;
  if (age < 86_400) return `${Math.floor(age / 3600)}h ago`;
  return `${Math.floor(age / 86_400)}d ago`;
}

/** Unix seconds → the RFC 3339 string `<time datetime>` expects. */
export function isoTime(at: number): string {
  return new Date(at * 1000).toISOString();
}
