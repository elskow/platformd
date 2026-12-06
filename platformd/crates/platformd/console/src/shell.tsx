import { Link } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import {
  Archive,
  Boxes,
  Container,
  FileCode2,
  GitBranch,
  LayoutDashboard,
  LayoutGrid,
  LogOut,
  Menu,
  Moon,
  ScrollText,
  Sun,
  Users,
  X,
} from "lucide-react";

import { useLogout, useSession } from "./api/hooks";
import { Button } from "@/components/ui/button";
import { CommandPalette } from "./palette";

const NAV = [
  { to: "/", label: "Dashboard", icon: LayoutDashboard },
  { to: "/apps", label: "Apps", icon: LayoutGrid },
  { to: "/projects", label: "Projects", icon: Boxes },
  { to: "/backups", label: "Backups", icon: Archive },
] as const;

const ADMIN = [
  { to: "/admin/github", label: "GitHub", icon: GitBranch },
  { to: "/admin/users", label: "Users", icon: Users },
  { to: "/admin/registries", label: "Registries", icon: Container },
  { to: "/admin/audit", label: "Audit log", icon: ScrollText },
] as const;

const navLink =
  "flex h-7 items-center gap-2 rounded-control px-2 text-[13px] text-muted no-underline transition-colors duration-[120ms] ease-quiet hover:bg-surface-2 hover:text-fg [@media(max-width:820px)]:h-11 [@media(max-width:820px)]:flex-row-reverse [@media(max-width:820px)]:justify-between [@media(max-width:820px)]:px-2.5 [@media(max-width:820px)]:text-[15px]";

function useTheme() {
  const [light, setLight] = useState(() => document.documentElement.dataset.theme === "light");

  const toggle = () => {
    const next = !light;
    setLight(next);
    const theme = next ? "light" : "dark";
    document.documentElement.dataset.theme = theme;
    try {
      localStorage.setItem("platformd-theme", theme);
      localStorage.setItem("theme", theme);
    } catch {
      // ignore storage errors
    }
  };

  return { light, toggle };
}

function ThemeToggle({
  light,
  onToggle,
  className = "",
}: {
  light: boolean;
  onToggle: () => void;
  className?: string;
}) {
  const label = light ? "Switch to dark mode" : "Switch to light mode";
  return (
    <Button
      type="button"
      variant="ghost"
      size="icon"
      className={`text-muted hover:text-fg ${className}`}
      aria-label={label}
      title={label}
      onClick={onToggle}
    >
      {light ? <Moon className="size-4" aria-hidden="true" /> : <Sun className="size-4" aria-hidden="true" />}
    </Button>
  );
}

function SignOutButton({ className = "" }: { className?: string }) {
  const logout = useLogout();
  if (logout.isError) {
    return (
      <Button
        type="button"
        variant="ghost"
        size="icon"
        className={`size-7 text-red hover:text-red ${className}`}
        aria-label="Sign out failed, try again"
        title="Sign out failed; click to retry"
        onClick={() => logout.mutate()}
      >
        <LogOut className="size-4" aria-hidden="true" />
      </Button>
    );
  }
  return (
    <Button
      type="button"
      variant="ghost"
      size="icon"
      className={`size-7 text-muted hover:text-fg ${className}`}
      aria-label="Sign out"
      title="Sign out"
      disabled={logout.isPending}
      onClick={() => logout.mutate()}
    >
      <LogOut className="size-4" aria-hidden="true" />
    </Button>
  );
}

function BrandLink({ onClick }: { onClick?: () => void }) {
  return (
    <Link className="flex items-center gap-2 text-[13px] font-semibold text-fg no-underline" to="/" onClick={onClick}>
      <span className="grid h-5 w-5 place-items-center rounded-control bg-accent text-[11px] font-bold text-accent-fg">
        p
      </span>
      <span>platformd</span>
    </Link>
  );
}

export function Shell({ children }: { children: React.ReactNode }) {
  const session = useSession();
  const { light, toggle } = useTheme();
  const [menuOpen, setMenuOpen] = useState(false);
  const canOperate = session.data?.can_operate ?? false;
  const closeMenu = () => setMenuOpen(false);

  useEffect(() => {
    if (!menuOpen) return;

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") setMenuOpen(false);
    };
    const mq = window.matchMedia("(max-width: 820px)");
    const onMediaChange = (e: MediaQueryListEvent) => {
      if (!e.matches) setMenuOpen(false);
    };

    document.addEventListener("keydown", onKeyDown);
    mq.addEventListener("change", onMediaChange);
    const prevOverflow = document.body.style.overflow;
    document.body.style.overflow = "hidden";

    return () => {
      document.removeEventListener("keydown", onKeyDown);
      mq.removeEventListener("change", onMediaChange);
      document.body.style.overflow = prevOverflow;
    };
  }, [menuOpen]);

  return (
    <div className="grid min-h-screen grid-cols-[224px_minmax(0,1fr)] [@media(max-width:820px)]:flex [@media(max-width:820px)]:flex-col">
      <header
        className={`sticky top-0 z-40 hidden h-13 shrink-0 items-center justify-between border-b border-border px-4 [@media(max-width:820px)]:flex ${
          menuOpen ? "bg-bg" : "bg-bg/95 backdrop-blur-sm"
        }`}
      >
        <BrandLink onClick={closeMenu} />
        <div className="flex items-center gap-2">
          <ThemeToggle light={light} onToggle={toggle} className="size-11 rounded-full border border-border" />
          <Button
            type="button"
            variant="ghost"
            size="icon"
            className="size-11 rounded-full border border-border text-fg"
            aria-expanded={menuOpen}
            aria-controls="shell-nav"
            aria-label={menuOpen ? "Close menu" : "Open menu"}
            onClick={() => setMenuOpen((open) => !open)}
          >
            {menuOpen ? <X className="size-4" aria-hidden="true" /> : <Menu className="size-4" aria-hidden="true" />}
          </Button>
        </div>
      </header>

      <aside
        id="shell-nav"
        className={`sticky top-0 z-30 flex h-screen flex-col border-r border-border bg-bg [@media(max-width:820px)]:fixed [@media(max-width:820px)]:inset-x-0 [@media(max-width:820px)]:bottom-0 [@media(max-width:820px)]:top-13 [@media(max-width:820px)]:h-auto [@media(max-width:820px)]:border-r-0 [@media(max-width:820px)]:transition-[opacity,transform,visibility] [@media(max-width:820px)]:duration-150 [@media(max-width:820px)]:ease-quiet ${
          menuOpen
            ? "[@media(max-width:820px)]:visible [@media(max-width:820px)]:translate-y-0 [@media(max-width:820px)]:opacity-100"
            : "[@media(max-width:820px)]:pointer-events-none [@media(max-width:820px)]:invisible [@media(max-width:820px)]:-translate-y-1 [@media(max-width:820px)]:opacity-0"
        }`}
      >
        <div className="flex h-13 shrink-0 items-center border-b border-border px-[0.9rem] [@media(max-width:820px)]:hidden">
          <BrandLink />
        </div>

        <div className="px-2 pt-2.5 [@media(max-width:820px)]:px-4 [@media(max-width:820px)]:pb-1 [@media(max-width:820px)]:pt-4">
          <CommandPalette />
        </div>

        <div className="flex-1 overflow-y-auto px-2 py-2.5 [@media(max-width:820px)]:px-4 [@media(max-width:820px)]:py-3">
          <nav aria-label="Platform" className="flex flex-col gap-0.5">
            {NAV.map((item) => (
              <Link
                key={item.to}
                className={navLink}
                to={item.to}
                onClick={closeMenu}
                activeOptions={{ exact: true }}
                activeProps={{
                  className: "bg-surface-2 font-medium text-fg",
                  "aria-current": "page",
                }}
              >
                <item.icon aria-hidden="true" className="size-4 shrink-0" />
                {item.label}
              </Link>
            ))}
            {canOperate ? (
              <Link
                className={navLink}
                to="/spec"
                onClick={closeMenu}
                activeOptions={{ exact: true }}
                activeProps={{
                  className: "bg-surface-2 font-medium text-fg",
                  "aria-current": "page",
                }}
              >
                <FileCode2 aria-hidden="true" className="size-4 shrink-0" />
                apps.yaml
              </Link>
            ) : null}
          </nav>

          {session.data?.can_administer ? (
            <nav
              aria-label="Admin"
              className="mt-4 flex flex-col gap-0.5 [@media(max-width:820px)]:mt-4 [@media(max-width:820px)]:border-t [@media(max-width:820px)]:border-border [@media(max-width:820px)]:pt-4"
            >
              <div className="px-2 pb-1 text-[11.5px] font-medium uppercase tracking-wider text-muted [@media(max-width:820px)]:px-2.5">
                Admin
              </div>
              {ADMIN.map((item) => (
                <Link
                  key={item.to}
                  className={navLink}
                  to={item.to}
                  onClick={closeMenu}
                  activeOptions={{ exact: true }}
                  activeProps={{
                    className: "bg-surface-2 font-medium text-fg",
                    "aria-current": "page",
                  }}
                >
                  <item.icon aria-hidden="true" className="size-4 shrink-0" />
                  {item.label}
                </Link>
              ))}
            </nav>
          ) : null}
        </div>

        <div className="mt-auto flex items-center gap-2 border-t border-border px-3 py-2.5 [@media(max-width:820px)]:order-first [@media(max-width:820px)]:mt-0 [@media(max-width:820px)]:border-b [@media(max-width:820px)]:border-t-0 [@media(max-width:820px)]:px-4 [@media(max-width:820px)]:py-3.5">
          <div className="flex min-w-0 items-center gap-2 [@media(max-width:820px)]:flex-1 [@media(max-width:820px)]:flex-row-reverse [@media(max-width:820px)]:justify-between">
            <span
              className="grid h-5.5 w-5.5 shrink-0 place-items-center rounded-full bg-surface-3 text-[11px] font-bold text-fg-2 [@media(max-width:820px)]:h-7 [@media(max-width:820px)]:w-7 [@media(max-width:820px)]:text-xs"
              aria-hidden="true"
            >
              {session.data?.user.slice(0, 1).toUpperCase() ?? ""}
            </span>
            <span className="truncate text-[12.5px] text-fg-2 [@media(max-width:820px)]:text-[14px] [@media(max-width:820px)]:font-medium [@media(max-width:820px)]:text-fg">
              {session.data?.user ?? ""}
            </span>
          </div>
          <div className="ml-auto flex items-center gap-1 [@media(max-width:820px)]:ml-0">
            <ThemeToggle light={light} onToggle={toggle} className="[@media(max-width:820px)]:hidden" />
            <SignOutButton className="[@media(max-width:820px)]:size-11 [@media(max-width:820px)]:rounded-full [@media(max-width:820px)]:border [@media(max-width:820px)]:border-border" />
          </div>
        </div>
      </aside>

      <main className="min-w-0 w-full flex-1 px-6 pb-16 pt-8 [@media(max-width:820px)]:px-3.5 [@media(max-width:820px)]:pb-12 [@media(max-width:820px)]:pt-[1.1rem] [@media(max-width:820px)]:[&>h1]:text-[17px]">
        {children}
      </main>
    </div>
  );
}
