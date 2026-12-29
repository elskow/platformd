export type Theme = "light" | "dark";

const STORAGE_KEY = "platformd-theme";
const LEGACY_STORAGE_KEY = "theme";
const COOKIE_KEY = "platformd-theme";
const COOKIE_MAX_AGE = 31_536_000;
const MULTI_LABEL_SUFFIXES: Record<string, true> = {
  "co.uk": true,
  "org.uk": true,
  "ac.uk": true,
  "gov.uk": true,
  "com.au": true,
  "net.au": true,
  "org.au": true,
  "co.jp": true,
  "co.nz": true,
  "com.br": true,
  "com.cn": true,
  "com.tr": true,
  "com.hk": true,
  "co.in": true,
  "co.za": true,
  "com.sg": true,
};

function sharedCookieDomain(hostname: string): string {
  if (hostname === "localhost" || hostname.includes(":") || /^\d{1,3}(?:\.\d{1,3}){3}$/.test(hostname)) {
    return "";
  }
  const labels = hostname.split(".").filter(Boolean);
  if (labels.length < 2) return "";
  const suffix = labels.slice(-2).join(".");
  const take = MULTI_LABEL_SUFFIXES[suffix] ? 3 : 2;
  return labels.slice(-take).join(".");
}

function readCookie(): Theme | undefined {
  try {
    const match = document.cookie.match(/(?:^|;\s*)platformd-theme=(light|dark)(?:;|$)/);
    return match?.[1] as Theme | undefined;
  } catch {
    return undefined;
  }
}

function readStorage(): Theme | undefined {
  try {
    const saved = localStorage.getItem(STORAGE_KEY) || localStorage.getItem(LEGACY_STORAGE_KEY);
    return saved === "light" || saved === "dark" ? saved : undefined;
  } catch {
    return undefined;
  }
}

export function readTheme(): Theme {
  return readCookie() ?? readStorage() ?? "dark";
}

export function applyTheme(theme: Theme, persist = true): void {
  const root = document.documentElement;
  const switching = Boolean(root.dataset.theme && root.dataset.theme !== theme);
  if (switching) {
    root.dataset.themeSwitching = "1";
  }
  root.dataset.theme = theme;
  root.style.colorScheme = theme;
  if (switching) {
    void root.offsetHeight;
    window.requestAnimationFrame(() => {
      delete root.dataset.themeSwitching;
    });
  }
  if (!persist) return;
  try {
    localStorage.setItem(STORAGE_KEY, theme);
    localStorage.setItem(LEGACY_STORAGE_KEY, theme);
  } catch {
  }
  try {
    const domain = sharedCookieDomain(location.hostname);
    const secure = location.protocol === "https:" ? "; Secure" : "";
    document.cookie = `${COOKIE_KEY}=${theme}; Path=/; Max-Age=${COOKIE_MAX_AGE}; SameSite=Lax${
      domain ? `; Domain=${domain}` : ""
    }${secure}`;
  } catch {
  }
}
