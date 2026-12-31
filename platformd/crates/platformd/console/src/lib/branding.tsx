import { createContext, useContext, useEffect, useState, type ReactNode } from "react";

export type RootMode = "landing" | "login" | "custom";

export interface PublicBranding {
  name: string;
  root_mode: RootMode;
  has_logo: boolean;
  has_favicon: boolean;
  accent_color: string | null;
  has_custom_css: boolean;
  support_url: string | null;
  footer_text: string | null;
  show_powered_by: boolean;
}

export type BrandingState = PublicBranding & { revision: number };

export const DEFAULT_BRANDING: PublicBranding = {
  name: "platformd",
  root_mode: "landing",
  has_logo: false,
  has_favicon: false,
  accent_color: null,
  has_custom_css: false,
  support_url: null,
  footer_text: null,
  show_powered_by: true,
};

const BrandingContext = createContext<BrandingState>({ ...DEFAULT_BRANDING, revision: 0 });

const CUSTOM_CSS_ID = "platformd-custom-branding-css";

let initialTitle: string | null = null;

function parseHex(color: string | null): [number, number, number] | null {
  if (!color || !/^#[0-9a-f]{6}$/i.test(color)) return null;
  return [
    Number.parseInt(color.slice(1, 3), 16),
    Number.parseInt(color.slice(3, 5), 16),
    Number.parseInt(color.slice(5, 7), 16),
  ];
}

function mixHex(rgb: [number, number, number], target: number, amount: number): string {
  const channel = (value: number) =>
    Math.round(value + (target - value) * amount)
      .toString(16)
      .padStart(2, "0");
  return `#${channel(rgb[0])}${channel(rgb[1])}${channel(rgb[2])}`;
}

function applyAccentColor(color: string | null) {
  const root = document.documentElement;
  const rgb = parseHex(color);
  if (!rgb) {
    root.style.removeProperty("--color-accent");
    root.style.removeProperty("--color-accent-hover");
    root.style.removeProperty("--color-accent-fg");
    return;
  }
  const hex = `#${rgb.map((value) => value.toString(16).padStart(2, "0")).join("")}`;
  const luminance = (0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2]) / 255;
  const hover = mixHex(rgb, luminance > 0.5 ? 0 : 255, 0.12);
  const fg = luminance > 0.62 ? "#111110" : "#ffffff";
  root.style.setProperty("--color-accent", hex);
  root.style.setProperty("--color-accent-hover", hover);
  root.style.setProperty("--color-accent-fg", fg);
}

function applyBrandingDom(branding: PublicBranding, revision: number) {
  if (typeof document === "undefined") return;

  if (initialTitle === null) initialTitle = document.title;
  const baseTitle = initialTitle || "platformd";
  const name = branding.name.trim() || DEFAULT_BRANDING.name;
  if (baseTitle.includes("platformd")) {
    document.title = baseTitle.replaceAll("platformd", name);
  } else if (!baseTitle) {
    document.title = name;
  }

  applyAccentColor(branding.accent_color);

  let favicon = document.querySelector<HTMLLinkElement>('link[rel="icon"]');
  if (!favicon) {
    favicon = document.createElement("link");
    favicon.rel = "icon";
    document.head.appendChild(favicon);
  }
  favicon.removeAttribute("type");
  favicon.setAttribute("href", `/favicon.svg?v=${revision}`);

  let customLink = document.getElementById(CUSTOM_CSS_ID) as HTMLLinkElement | null;
  if (branding.has_custom_css) {
    if (!customLink) {
      customLink = document.createElement("link");
      customLink.id = CUSTOM_CSS_ID;
      customLink.rel = "stylesheet";
      document.head.appendChild(customLink);
    }
    customLink.setAttribute("href", `/api/branding/custom.css?v=${revision}`);
  } else if (customLink) {
    customLink.remove();
  }
}

export function BrandingProvider({ children }: { children: ReactNode }) {
  const [branding, setBranding] = useState<BrandingState>({
    ...DEFAULT_BRANDING,
    revision: 0,
  });

  useEffect(() => {
    let alive = true;
    let requestSeq = 0;
    let revision = 0;
    const refresh = () => {
      const seq = ++requestSeq;
      fetch("/api/branding", { credentials: "same-origin" })
        .then((res) => (res.ok ? (res.json() as Promise<Partial<PublicBranding>>) : null))
        .then((data) => {
          if (!alive || !data || seq !== requestSeq) return;
          const next: PublicBranding = {
            name: typeof data.name === "string" && data.name.trim() ? data.name : DEFAULT_BRANDING.name,
            root_mode:
              data.root_mode === "login" || data.root_mode === "custom" ? data.root_mode : "landing",
            has_logo: Boolean(data.has_logo),
            has_favicon: Boolean(data.has_favicon),
            accent_color: typeof data.accent_color === "string" ? data.accent_color : null,
            has_custom_css: Boolean(data.has_custom_css),
            support_url: typeof data.support_url === "string" ? data.support_url : null,
            footer_text: typeof data.footer_text === "string" ? data.footer_text : null,
            show_powered_by: data.show_powered_by !== false,
          };
          revision += 1;
          setBranding({ ...next, revision });
          applyBrandingDom(next, revision);
        })
        .catch(() => {});
    };

    refresh();
    const onUpdated = () => refresh();
    window.addEventListener("platformd:branding-updated", onUpdated);
    return () => {
      alive = false;
      window.removeEventListener("platformd:branding-updated", onUpdated);
    };
  }, []);

  return <BrandingContext.Provider value={branding}>{children}</BrandingContext.Provider>;
}

export function useBranding(): BrandingState {
  return useContext(BrandingContext);
}

export function notifyBrandingUpdated() {
  if (typeof window !== "undefined") {
    window.dispatchEvent(new CustomEvent("platformd:branding-updated"));
  }
}
