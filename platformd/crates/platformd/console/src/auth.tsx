import { StrictMode, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { ArrowRight, CircleNotch, Eye, EyeSlash, WarningCircle } from "@phosphor-icons/react";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import "@fontsource-variable/geist";
import "@fontsource-variable/geist-mono";
import "./styles/theme.css";
import { ThemeToggle, useTheme } from "./theme-toggle";
import { RuntimePipelineIllustration } from "./auth-illustration/pipeline";

type Mode = "login" | "setup" | "register";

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
  const { light, toggle } = useTheme();
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [showPassword, setShowPassword] = useState(false);
  const [error, setError] = useState("");
  const [pending, setPending] = useState(false);
  const [offersRegister, setOffersRegister] = useState(false);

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
    if (copy.confirm && password !== confirm) {
      setError("The two passwords do not match.");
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
      <main className="flex min-h-screen flex-col justify-between px-6 py-8 sm:px-10">
        {/* Top Brand Lockup */}
        <header className="flex items-center justify-center pt-1">
          <a href="/auth/login" className="inline-flex items-center gap-2.5 text-fg no-underline hover:no-underline">
            <span
              className="grid size-7 place-items-center rounded-control bg-accent font-mono text-[13px] font-bold tracking-tight text-accent-fg"
              aria-hidden="true"
            >
              p
            </span>
            <span className="text-[15px] font-semibold tracking-[-0.02em] text-fg">platformd</span>
          </a>
        </header>

        {/* Centered Form */}
        <div className="mx-auto my-auto w-full max-w-[320px] py-10">
          <div className="mb-6 text-center">
            <h1 className="m-0 text-[22px] font-semibold tracking-[-0.025em] text-fg">{copy.title}</h1>
            <p className="m-0 mt-1.5 text-[13px] text-muted">{copy.sub}</p>
          </div>

          {error ? (
            <div
              className="mb-4 flex items-start gap-2 rounded-card border border-red-border bg-red-soft px-3.5 py-2.5 text-[12.5px] text-red"
              role="alert"
            >
              <WarningCircle className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
              <span>{error}</span>
            </div>
          ) : null}

          <form method="post" action={endpoint} onSubmit={submit} className="flex flex-col gap-4">
            <div className="flex flex-col gap-1.5">
              <Label htmlFor="username" className="text-[12.5px] font-medium text-fg-2">
                Username
              </Label>
              <Input
                id="username"
                name="username"
                autoComplete="username"
                placeholder="Enter your username"
                required
                autoFocus
                value={username}
                onChange={(e) => setUsername(e.target.value)}
                className="h-9 rounded-control bg-surface px-3 text-[13px]"
              />
              {copy.confirm ? (
                <p className="m-0 text-[11.5px] text-muted">3–32 characters: lowercase letters, digits, ., -, or _</p>
              ) : null}
            </div>

            <div className="flex flex-col gap-1.5">
              <Label htmlFor="password" className="text-[12.5px] font-medium text-fg-2">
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
                  onChange={(e) => setPassword(e.target.value)}
                  className="h-9 rounded-control bg-surface pl-3 pr-10 text-[13px]"
                />
                <button
                  type="button"
                  tabIndex={-1}
                  aria-label={showPassword ? "Hide password" : "Show password"}
                  onClick={() => setShowPassword((visible) => !visible)}
                  className="absolute right-2 top-1/2 grid size-6 -translate-y-1/2 cursor-pointer place-items-center rounded-code text-faint transition-colors hover:text-fg"
                >
                  {showPassword ? (
                    <EyeSlash className="size-4" aria-hidden="true" />
                  ) : (
                    <Eye className="size-4" aria-hidden="true" />
                  )}
                </button>
              </div>
              {copy.confirm ? <p className="m-0 text-[11.5px] text-muted">At least 10 characters.</p> : null}
            </div>

            {copy.confirm ? (
              <div className="flex flex-col gap-1.5">
                <Label htmlFor="confirm" className="text-[12.5px] font-medium text-fg-2">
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
                  onChange={(e) => setConfirm(e.target.value)}
                  className="h-9 rounded-control bg-surface px-3 text-[13px]"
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
              {!pending ? <ArrowRight className="size-3.5" weight="bold" aria-hidden="true" /> : null}
            </Button>
          </form>

          {mode === "login" && offersRegister ? (
            <p className="mt-5 text-center text-[12.5px] text-muted">
              Don&apos;t have an account?{" "}
              <a className="font-medium text-fg underline underline-offset-4 hover:text-fg-2" href="/auth/register">
                Create one
              </a>
            </p>
          ) : null}

          {mode === "register" ? (
            <p className="mt-5 text-center text-[12.5px] text-muted">
              Already have an account?{" "}
              <a className="font-medium text-fg underline underline-offset-4 hover:text-fg-2" href="/auth/login">
                Sign in
              </a>
            </p>
          ) : null}
        </div>

        {/* Bottom Console Footer */}
        <footer className="flex items-center justify-center gap-2 pb-1 text-[11.5px] text-muted">platformd</footer>
      </main>

      {/* Right Inset Illustration Panel */}
      <aside className="hidden p-3.5 lg:block" aria-hidden="true">
        <RuntimePipelineIllustration active={pending} />
      </aside>
    </div>
  );
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <AuthPage />
  </StrictMode>,
);
