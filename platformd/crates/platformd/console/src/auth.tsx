import { StrictMode, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { ArrowRight, ArrowUpRight, CircleNotch, Eye, EyeSlash, WarningCircle } from "@phosphor-icons/react";

import { BrandMark } from "@/components/brand-mark";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { BrandingProvider, useBranding } from "@/lib/branding";
import "@fontsource-variable/geist";
import "@fontsource-variable/geist-mono";
import "./styles/theme.css";
import { ThemeToggle, useTheme } from "./theme-toggle";
import { DaemonAuthScene } from "./auth-illustration/daemon-scene";
import type { AuthFocus } from "./auth-illustration/types";

type Mode = "login" | "setup" | "register";

const GITHUB_URL = "https://github.com/elskow/platformd";

const MODES: Record<Mode, { title: string; sub: string; submit: string; confirm: boolean; autocomplete: string }> = {
  login: {
    title: "Welcome back",
    sub: "Sign in to your platformd console.",
    submit: "Sign in",
    confirm: false,
    autocomplete: "current-password",
  },
  setup: {
    title: "Create owner account",
    sub: "Set up the first owner for this console.",
    submit: "Create owner account",
    confirm: true,
    autocomplete: "new-password",
  },
  register: {
    title: "Create an account",
    sub: "Register a viewer account for this console.",
    submit: "Create account",
    confirm: true,
    autocomplete: "new-password",
  },
};

function serverMode(): Mode {
  const path = window.location.pathname;
  if (path === "/auth/setup") return "setup";
  if (path === "/auth/register") return "register";
  return "login";
}

interface ModeResponse {
  mode?: Mode;
  redirect?: string;
  register?: boolean;
}

function safeNext(raw: string | null): string {
  if (!raw || !raw.startsWith("/") || raw.startsWith("//") || raw.startsWith("/\\")) {
    return "/";
  }
  return raw;
}

async function postAuth(path: string, body: Record<string, string>): Promise<{ redirect?: string }> {
  const response = await fetch(path, {
    method: "POST",
    headers: {
      "Content-Type": "application/json",
      "X-CSRF-Token": "",
    },
    credentials: "same-origin",
    body: JSON.stringify(body),
  });
  const raw = await response.text();
  let parsed: unknown = {};
  if (raw) {
    try {
      parsed = JSON.parse(raw);
    } catch {
      if (!response.ok) {
        throw new Error(response.statusText || "Something went wrong. Try again.");
      }
      throw new Error("Server returned an unexpected response.");
    }
  }
  const data = (parsed ?? {}) as { error?: string; retry_after?: number };
  if (!response.ok) {
    throw new Error(data.error ?? "Something went wrong. Try again.");
  }
  return parsed as { redirect?: string };
}


function AuthPage() {
  const mode = serverMode();
  const copy = MODES[mode];
  const branding = useBranding();
  const { light, toggle } = useTheme();
  const footerHref = branding.support_url ?? (branding.show_powered_by ? GITHUB_URL : null);
  const sub =
    mode === "login"
      ? `Sign in to your ${branding.name} console.`
      : copy.sub;
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [showPassword, setShowPassword] = useState(false);
  const [error, setError] = useState("");
  const [pending, setPending] = useState(false);
  const [offersRegister, setOffersRegister] = useState(false);
  const [focus, setFocus] = useState<AuthFocus>("idle");
  const [errorKey, setErrorKey] = useState(0);
  const [errorDismissed, setErrorDismissed] = useState(false);

  useEffect(() => {
    let alive = true;
    fetch("/api/auth/mode", { credentials: "same-origin" })
      .then((response) => response.json() as Promise<ModeResponse>)
      .then((data) => {
        if (!alive) return;
        if (data.redirect) {
          window.location.assign(data.redirect);
        } else if (mode === "login" && data.mode === "setup") {
          window.location.assign("/auth/setup");
        } else if (mode === "setup" && data.mode === "login") {
          window.location.assign("/auth/login");
        } else if (mode === "login") {
          setOffersRegister(data.register === true);
        }
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [mode]);

  const next = safeNext(new URLSearchParams(window.location.search).get("next"));
  const endpoint = mode === "login" ? "/api/auth/login" : mode === "setup" ? "/api/auth/setup" : "/api/auth/register";

  async function submit(event: React.FormEvent) {
    event.preventDefault();
    if (pending) return;
    setError("");
    if (!username.trim()) {
      setError("Enter your username.");
      setErrorDismissed(false);
      setErrorKey((n) => n + 1);
      document.getElementById("username")?.focus();
      return;
    }
    if (!password) {
      setError("Enter your password.");
      setErrorDismissed(false);
      setErrorKey((n) => n + 1);
      document.getElementById("password")?.focus();
      return;
    }
    if (copy.confirm && password !== confirm) {
      setError("The two passwords do not match.");
      setErrorDismissed(false);
      setErrorKey((n) => n + 1);
      document.getElementById("confirm")?.focus();
      return;
    }
    setPending(true);
    try {
      const body: Record<string, string> = { username, password };
      if (copy.confirm) body.confirm = confirm;
      if (mode === "login" && next !== "/") body.next = next;
      const data = await postAuth(endpoint, body);
      window.location.assign(data.redirect ? safeNext(data.redirect) : next);
    } catch (e) {
      setError(e instanceof Error ? e.message : "Something went wrong. Try again.");
      setErrorDismissed(false);
      setErrorKey((n) => n + 1);
      setPending(false);
    }
  }

  return (
    <div className="relative grid min-h-screen bg-bg lg:grid-cols-[minmax(420px,38%)_1fr]">
      <ThemeToggle
        light={light}
        onToggle={toggle}
        className="absolute right-4 top-4 z-50 size-8 rounded-control border border-border bg-surface sm:right-6 sm:top-6"
      />
      {/* Left Auth Column */}
      <main className="flex min-h-screen flex-col px-6 py-8 sm:px-10">
        {/* Centered Form */}
        <div className="mx-auto my-auto w-full max-w-[320px] py-10">
          <div className="mb-6 text-center">
            <h1 className="m-0 text-[22px] font-semibold tracking-[-0.025em] text-fg">{copy.title}</h1>
            <p className="m-0 mt-1.5 text-[13px] text-muted">{sub}</p>
          </div>

          {error ? (
            <div
              className="mb-4 flex items-start gap-2 rounded-card border border-red-border bg-red-soft px-3.5 py-2.5 text-[13px] text-red"
              role="alert"
            >
              <WarningCircle className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
              <span>{error}</span>
            </div>
          ) : null}

          <form method="post" action={endpoint} noValidate onSubmit={submit} className="flex flex-col gap-4">
            <div className="flex flex-col gap-1.5">
              <Label htmlFor="username" className="text-[13px] font-medium text-fg-2">
                Username
              </Label>
              <Input
                id="username"
                name="username"
                autoComplete="username"
                spellCheck={false}
                autoCapitalize="none"
                autoCorrect="off"
                placeholder="Enter your username"
                required
                autoFocus
                value={username}
                onFocus={() => setFocus("username")}
                onBlur={() => setFocus("idle")}
                onChange={(e) => {
                  setUsername(e.target.value);
                  setErrorDismissed(true);
                }}
                className="h-9 rounded-control bg-surface px-3 text-[13px] [@media(max-width:820px)]:h-11 [@media(max-width:820px)]:text-[1rem]"
              />
              {copy.confirm ? (
                <p className="m-0 text-[12px] text-muted">3–32 characters: lowercase letters, digits, ., -, or _</p>
              ) : null}
            </div>

            <div className="flex flex-col gap-1.5">
              <Label htmlFor="password" className="text-[13px] font-medium text-fg-2">
                Password
              </Label>
              <div className="relative">
                <Input
                  id="password"
                  name="password"
                  type={showPassword ? "text" : "password"}
                  autoComplete={copy.autocomplete}
                  placeholder="••••••••"
                  required
                  value={password}
                  onFocus={() => setFocus("password")}
                  onBlur={() => setFocus("idle")}
                  onChange={(e) => {
                    setPassword(e.target.value);
                    setErrorDismissed(true);
                  }}
                  className="h-9 rounded-control bg-surface pl-3 pr-11 text-[13px] [@media(max-width:820px)]:h-11 [@media(max-width:820px)]:pr-12 [@media(max-width:820px)]:text-[1rem]"
                />
                <button
                  type="button"
                  aria-label={showPassword ? "Hide password" : "Show password"}
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => setShowPassword((visible) => !visible)}
                  className="absolute right-1 top-1/2 grid size-8 -translate-y-1/2 cursor-pointer place-items-center rounded-code text-faint transition-colors hover:text-fg [@media(max-width:820px)]:size-10"
                >
                  {showPassword ? (
                    <EyeSlash className="size-4" aria-hidden="true" />
                  ) : (
                    <Eye className="size-4" aria-hidden="true" />
                  )}
                </button>
              </div>
              {copy.confirm ? <p className="m-0 text-[12px] text-muted">At least 10 characters.</p> : null}
            </div>

            {copy.confirm ? (
              <div className="flex flex-col gap-1.5">
                <Label htmlFor="confirm" className="text-[13px] font-medium text-fg-2">
                  Confirm password
                </Label>
                <Input
                  id="confirm"
                  name="confirm"
                  type={showPassword ? "text" : "password"}
                  autoComplete="new-password"
                  placeholder="••••••••"
                  required
                  value={confirm}
                  onFocus={() => setFocus("confirm")}
                  onBlur={() => setFocus("idle")}
                  onChange={(e) => {
                    setConfirm(e.target.value);
                    setErrorDismissed(true);
                  }}
                  className="h-9 rounded-control bg-surface px-3 text-[13px] [@media(max-width:820px)]:h-11 [@media(max-width:820px)]:text-[1rem]"
                />
              </div>
            ) : null}

            <Button
              className="mt-1.5 w-full gap-2"
              size="lg"
              variant="primary"
              type="submit"
              disabled={pending}
            >
              {pending ? <CircleNotch className="size-4 motion-safe:animate-spin" aria-hidden="true" /> : null}
              <span>{copy.submit}</span>
              {!pending ? <ArrowRight className="size-3.5" aria-hidden="true" /> : null}
            </Button>
          </form>

          {mode === "login" && offersRegister ? (
            <p className="mt-5 text-center text-[13px] text-muted">
              Don&apos;t have an account?{" "}
              <a className="font-medium text-fg underline underline-offset-4 hover:text-fg-2" href="/auth/register">
                Create one
              </a>
            </p>
          ) : null}

          {mode === "register" ? (
            <p className="mt-5 text-center text-[13px] text-muted">
              Already have an account?{" "}
              <a className="font-medium text-fg underline underline-offset-4 hover:text-fg-2" href="/auth/login">
                Sign in
              </a>
            </p>
          ) : null}
        </div>

        {/* Bottom Console Footer */}
        <footer className="flex flex-col items-center justify-center gap-1 pb-1">
          {footerHref ? (
            <a
              href={footerHref}
              target="_blank"
              rel="noreferrer"
              aria-label={branding.name}
              className="group relative inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-[12px] font-medium tracking-[-0.01em] text-muted no-underline transition-colors hover:text-fg hover:no-underline focus-visible:text-fg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-fg focus-visible:ring-offset-2 focus-visible:ring-offset-bg"
            >
              <BrandMark className="size-4" />
              <span>{branding.name}</span>
              <ArrowUpRight className="size-3 opacity-60" aria-hidden="true" />
            </a>
          ) : (
            <span className="inline-flex items-center gap-1.5 px-2.5 py-1 text-[12px] font-medium tracking-[-0.01em] text-muted">
              <BrandMark className="size-4" />
              <span>{branding.name}</span>
            </span>
          )}
          {branding.footer_text ? (
            <span className="text-[11px] text-faint">{branding.footer_text}</span>
          ) : null}
          {branding.show_powered_by && branding.name !== "platformd" ? (
            <span className="text-[11px] text-faint">Powered by platformd</span>
          ) : null}
        </footer>
      </main>

      {/* Right Inset Illustration Panel */}
      <aside className="hidden p-2 pl-0 lg:block">
        <DaemonAuthScene
          mood={{
            focus,
            usernameLength: username.length,
            passwordVisible: showPassword,
            pending,
            hasError: Boolean(error) && !errorDismissed,
            errorKey,
          }}
        />
      </aside>
    </div>
  );
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <BrandingProvider>
      <AuthPage />
    </BrandingProvider>
  </StrictMode>,
);
