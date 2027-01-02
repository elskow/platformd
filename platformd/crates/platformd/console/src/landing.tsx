import { ArrowRight, GithubLogo } from "@phosphor-icons/react";
import { StrictMode, useEffect, useLayoutEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";

import { BrandMark } from "@/components/brand-mark";
import { BrandingProvider, useBranding } from "@/lib/branding";
import { handleTabListKeyDown } from "@/lib/a11y";
import "@fontsource-variable/geist";
import "@fontsource-variable/geist-mono";
import { FaqSection } from "./landing/faq-section";
import { HeroDemo, type DemoTab } from "./landing/hero-demo";
import { NixWorkflow } from "./landing/nix-workflow";
import { UnderTheHood } from "./landing/under-the-hood";
import "./styles/theme.css";
import { ThemeToggle, useTheme } from "./theme-toggle";

const GITHUB_URL = "https://github.com/elskow/platformd";

interface ModeResponse {
  mode?: "login" | "setup" | "register";
  redirect?: string;
  register?: boolean;
}

const DEMO_TABS: { id: DemoTab; label: string }[] = [
  { id: "apps", label: "Apps" },
  { id: "waking", label: "Waking up" },
  { id: "backups", label: "Backups" },
];

function LandingPage() {
  const { light, toggle } = useTheme();
  const branding = useBranding();
  const repoUrl = branding.support_url ?? (branding.show_powered_by ? GITHUB_URL : null);
  const [activeTab, setActiveTab] = useState<DemoTab>("apps");
  const [offersRegister, setOffersRegister] = useState(false);
  const tabListRef = useRef<HTMLDivElement>(null);
  const tabRefs = useRef<Record<DemoTab, HTMLButtonElement | null>>({
    apps: null,
    waking: null,
    backups: null,
  });
  const [pillStyle, setPillStyle] = useState<{ left: number; width: number; ready: boolean }>({
    left: 0,
    width: 0,
    ready: false,
  });

  useLayoutEffect(() => {
    const updatePill = () => {
      const btn = tabRefs.current[activeTab];
      if (!btn) return;
      setPillStyle({ left: btn.offsetLeft, width: btn.offsetWidth, ready: true });
    };
    updatePill();
    const list = tabListRef.current;
    if (!list || typeof ResizeObserver === "undefined") {
      window.addEventListener("resize", updatePill);
      return () => window.removeEventListener("resize", updatePill);
    }
    const ro = new ResizeObserver(updatePill);
    ro.observe(list);
    return () => ro.disconnect();
  }, [activeTab]);

  useEffect(() => {
    let alive = true;
    fetch("/api/auth/mode", { credentials: "same-origin" })
      .then((res) => res.json() as Promise<ModeResponse>)
      .then((data) => {
        if (!alive) return;
        if (data.register === true) setOffersRegister(true);
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, []);

  return (
    <div className="min-h-screen bg-[#ffffff] pt-3 text-fg sm:pt-6 dark:bg-[#0c0c0b]">
      {/* Inset Atmospheric Hero Banner */}
      <header className="relative mx-3 overflow-hidden rounded-[24px] border border-black/[0.06] px-5 pt-5 sm:mx-6 sm:px-10 sm:pt-6 dark:border-white/[0.08]">
        {/* Layered Tangerine & Mint Mesh Wash */}
        <div
          aria-hidden="true"
          className="pd-mesh-drift pointer-events-none absolute -inset-6"
          style={{
            background: light
              ? [
                  "radial-gradient(62% 72% at 14% 28%, rgba(251, 146, 60, 0.30) 0%, transparent 66%)",
                  "radial-gradient(58% 68% at 88% 22%, rgba(110, 231, 160, 0.30) 0%, transparent 64%)",
                  "radial-gradient(54% 64% at 48% 92%, rgba(253, 186, 116, 0.24) 0%, transparent 70%)",
                  "radial-gradient(48% 58% at 82% 88%, rgba(110, 231, 160, 0.22) 0%, transparent 68%)",
                  "#fbfaf7",
                ].join(", ")
              : [
                  "radial-gradient(62% 72% at 14% 28%, rgba(251, 146, 60, 0.14) 0%, transparent 66%)",
                  "radial-gradient(58% 68% at 88% 22%, rgba(110, 231, 160, 0.14) 0%, transparent 64%)",
                  "radial-gradient(54% 64% at 50% 96%, rgba(251, 146, 60, 0.10) 0%, transparent 70%)",
                  "#121210",
                ].join(", "),
          }}
        />

        <div className="relative z-10 flex flex-col items-center">
          {/* Open Original Top Bar */}
          <nav aria-label="Primary" className="mx-auto flex w-full max-w-[1040px] items-center justify-between gap-4">
            <a
              href="/"
              className="group inline-flex items-center gap-2.5 text-[14px] font-semibold tracking-[-0.015em] text-[#111110] no-underline hover:no-underline dark:text-[#f4f3ef]"
            >
              <BrandMark className="size-6" />
              <span>{branding.name}</span>
            </a>

            <div className="flex items-center gap-2 sm:gap-2.5">
              {repoUrl ? (
                <a
                  href={repoUrl}
                  target="_blank"
                  rel="noreferrer"
                  aria-label="Support or repository link"
                  title="Repository"
                  className="grid size-9 place-items-center rounded-full border border-black/10 bg-white/65 text-[#111110]/80 backdrop-blur-sm transition-colors hover:bg-white hover:text-[#111110] dark:border-white/12 dark:bg-white/[0.06] dark:text-[#f4f3ef]/80 dark:hover:bg-white/[0.12] dark:hover:text-[#f4f3ef]"
                >
                  <GithubLogo className="size-4" aria-hidden="true" />
                </a>
              ) : null}
              <ThemeToggle
                light={light}
                onToggle={toggle}
                className="size-9 rounded-full border border-black/10 bg-white/65 backdrop-blur-sm hover:bg-white dark:border-white/12 dark:bg-white/[0.06] dark:hover:bg-white/[0.12]"
              />
            </div>
          </nav>

          {/* Primary Headline */}
          <h1 className="pd-hero-rise m-0 mt-10 max-w-[720px] text-center text-[34px] font-semibold leading-[1.06] tracking-[-0.035em] text-[#111110] sm:mt-12 sm:text-[48px] md:text-[56px] dark:text-[#f4f3ef]">
            Run your apps on one server.
            <br />
            Sleep them when idle.
          </h1>

          <p
            className="pd-hero-rise m-0 mt-4 max-w-[540px] text-center text-[14px] leading-relaxed text-[#575652] sm:text-[16px] dark:text-[#9f9d95]"
            style={{ animationDelay: "40ms" }}
          >
            Build from Nix flakes or container images, auto-route web apps with zero port config, and sleep idle
            workloads on one rootless Podman host.
          </p>

          {/* Centered Pill CTAs */}
          <div
            className="pd-hero-rise mt-7 flex flex-wrap items-center justify-center gap-3"
            style={{ animationDelay: "70ms" }}
          >
            <a
              href="/auth/login"
              className="group inline-flex h-11 items-center gap-2 rounded-full bg-[#111110] px-6 text-[14px] font-medium text-[#ffffff] no-underline transition-[background-color,border-color,transform] duration-150 hover:bg-[#2a2a28] hover:no-underline active:scale-[0.98] dark:bg-[#f4f3ef] dark:text-[#111110] dark:hover:bg-[#e2e0d8]"
            >
              <span>Sign in</span>
              <ArrowRight
                className="size-3.5 transition-transform duration-150 group-hover:translate-x-0.5"
                weight="bold"
                aria-hidden="true"
              />
            </a>
            {offersRegister ? (
              <a
                href="/auth/register"
                className="inline-flex h-11 items-center rounded-full border border-black/10 bg-white/90 px-6 text-[14px] font-medium text-[#111110] no-underline transition-[background-color,border-color,transform] duration-150 hover:bg-white hover:no-underline active:scale-[0.98] dark:border-white/15 dark:bg-white/10 dark:text-[#f4f3ef] dark:hover:bg-white/15"
              >
                Create account
              </a>
            ) : (
              <a
                href="#under-the-hood"
                className="inline-flex h-11 items-center rounded-full border border-black/10 bg-white/90 px-6 text-[14px] font-medium text-[#111110] no-underline transition-[background-color,border-color,transform] duration-150 hover:bg-white hover:no-underline active:scale-[0.98] dark:border-white/15 dark:bg-white/10 dark:text-[#f4f3ef] dark:hover:bg-white/15"
              >
                See how it works
              </a>
            )}
          </div>

          {/* Bottom-Anchored Real Console Recording with Peeking Daemon Buddy */}
          <div className="pd-hero-rise mt-14 w-full sm:mt-16" style={{ animationDelay: "130ms" }}>
            <HeroDemo activeTab={activeTab} />
          </div>
        </div>
      </header>

      {/* Centered Editorial Column */}
      <main className="mx-auto max-w-[960px] md:border-x md:border-border/75">
        {/* 3-Tab Demo Mode Switcher */}
        <section aria-label="platformd demos" className="flex items-center justify-center gap-3 px-4 pb-2 pt-7 md:px-4 md:py-10">
          <span
            aria-hidden="true"
            className="h-px flex-1 bg-gradient-to-r from-transparent to-border/80 md:hidden"
          />
          <div
            ref={tabListRef}
            role="tablist"
            aria-label="Console preview tabs"
            onKeyDown={(event) =>
              handleTabListKeyDown(
                event,
                DEMO_TABS.map((t) => t.id),
                activeTab,
                setActiveTab,
              )
            }
            className="relative inline-flex shrink-0 items-center justify-center gap-0.5 rounded-full border border-border/80 bg-surface-2 p-1 sm:gap-1"
          >
            <span
              aria-hidden="true"
              className={`pointer-events-none absolute inset-y-1 left-0 rounded-full bg-surface shadow-[0_1px_3px_rgba(0,0,0,0.08)] dark:bg-surface-3 dark:shadow-[0_1px_3px_rgba(0,0,0,0.35)] ${
                pillStyle.ready
                  ? "opacity-100 transition-[transform,width] duration-[260ms] ease-[cubic-bezier(0.16,1,0.3,1)]"
                  : "opacity-0"
              }`}
              style={{
                width: pillStyle.width,
                transform: `translateX(${pillStyle.left}px)`,
              }}
            />
            {DEMO_TABS.map((tab) => {
              const selected = activeTab === tab.id;
              return (
                <button
                  key={tab.id}
                  ref={(el) => {
                    tabRefs.current[tab.id] = el;
                  }}
                  type="button"
                  role="tab"
                  aria-selected={selected}
                  tabIndex={selected ? 0 : -1}
                  onClick={() => setActiveTab(tab.id)}
                  className={`relative z-10 cursor-pointer whitespace-nowrap rounded-full px-3 py-1.5 text-[13px] font-medium transition-colors duration-150 sm:px-4 [@media(max-width:820px)]:min-h-10 ${
                    selected
                      ? pillStyle.ready
                        ? "text-fg"
                        : "bg-surface text-fg shadow-[0_1px_3px_rgba(0,0,0,0.08)] dark:bg-surface-3 dark:shadow-[0_1px_3px_rgba(0,0,0,0.35)]"
                      : "text-muted hover:text-fg"
                  }`}
                >
                  {tab.label}
                </button>
              );
            })}
          </div>
          <span
            aria-hidden="true"
            className="h-px flex-1 bg-gradient-to-l from-transparent to-border/80 md:hidden"
          />
        </section>

        <NixWorkflow />
        <UnderTheHood />
        <FaqSection />

        {/* Ultra-Minimal Footer */}
        <footer className="flex flex-col items-center gap-3 px-6 py-12 text-center md:border-t md:border-border/80 md:py-14">
          <a
            href="/auth/login"
            className="group inline-flex items-center gap-2 text-[13px] font-semibold tracking-[-0.015em] text-fg no-underline hover:no-underline"
          >
            <BrandMark className="size-5" />
            <span>{branding.name}</span>
          </a>
          {branding.footer_text ? (
            <p className="m-0 text-[12px] text-muted">{branding.footer_text}</p>
          ) : null}
          <div className="flex flex-wrap items-center justify-center gap-x-3 gap-y-1 font-mono text-[11px] uppercase tracking-[0.08em] text-faint">
            {repoUrl ? (
              <>
                <a
                  href={repoUrl}
                  target="_blank"
                  rel="noreferrer"
                  className="inline-flex items-center gap-1.5 text-faint no-underline hover:text-fg hover:underline"
                >
                  <GithubLogo className="size-3.5" aria-hidden="true" />
                  <span>{branding.support_url ? "Support" : "GitHub"}</span>
                </a>
                <span aria-hidden="true">·</span>
              </>
            ) : null}
            <a href="/auth/login" className="text-faint no-underline hover:text-fg hover:underline">
              Sign in
            </a>
            {offersRegister ? (
              <>
                <span aria-hidden="true">·</span>
                <a href="/auth/register" className="text-faint no-underline hover:text-fg hover:underline">
                  Create account
                </a>
              </>
            ) : null}
          </div>
        </footer>
      </main>
    </div>
  );
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <BrandingProvider>
      <LandingPage />
    </BrandingProvider>
  </StrictMode>,
);
