import { Link, useRouterState } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import {
  Archive,
  FileCode,
  GitBranch,
  GridFour,
  List,
  Package,
  Scroll,
  SignOut,
  SlidersHorizontal,
  SquaresFour,
  Users,
  X,
} from "@phosphor-icons/react";

import { useDashboard, useEventStream, useLogout, useSession } from "./api/hooks";
import {
  resolveRouteChrome,
  SheetHeaderProvider,
  useIsDesktop,
  useSheetHeaderSlots,
} from "@/components/sheet-header";
import { BrandMark } from "@/components/brand-mark";
import { UnsavedDialogProvider } from "@/components/unsaved-dialog";
import { Button } from "@/components/ui/button";
import { Tooltip } from "@/components/ui/tooltip";
import { useBranding } from "@/lib/branding";
import { CommandPalette } from "./palette";
import { ThemeToggle, useTheme } from "./theme-toggle";

const PRIMARY_NAV = [
  { to: "/", label: "Dashboard", icon: SquaresFour },
  { to: "/apps", label: "Apps", icon: GridFour },
  { to: "/backups", label: "Backups", icon: Archive },
] as const;

const navLink =
  "flex h-8 items-center gap-2.5 rounded-control px-2.5 text-[13px] text-muted no-underline transition-colors duration-150 ease-quiet hover:bg-surface-2 hover:text-fg hover:no-underline [@media(max-width:820px)]:min-h-11 [@media(max-width:820px)]:px-3 [@media(max-width:820px)]:text-[14px]";

const activeNavProps = {
  className: "bg-surface-2 font-medium text-fg hover:bg-surface-2",
  "aria-current": "page" as const,
};

function SignOutButton({ className = "" }: { className?: string }) {
  const logout = useLogout();
  if (logout.isError) {
    return (
      <Tooltip content="Sign out failed; click to retry" side="top">
        <Button
          type="button"
          variant="ghost"
          size="iconSm"
          className={`text-red hover:bg-red-soft hover:text-red ${className}`}
          aria-label="Sign out failed, try again"
          onClick={() => logout.mutate()}
        >
          <SignOut className="size-4" aria-hidden="true" />
        </Button>
      </Tooltip>
    );
  }
  return (
    <Tooltip content="Sign out" side="top">
      <Button
        type="button"
        variant="ghost"
        size="iconSm"
        className={`text-muted hover:text-fg ${className}`}
        aria-label="Sign out"
        disabled={logout.isPending}
        onClick={() => logout.mutate()}
      >
        <SignOut className="size-4" aria-hidden="true" />
      </Button>
    </Tooltip>
  );
}

function BrandLink({ onClick }: { onClick?: () => void }) {
  const branding = useBranding();
  return (
    <Link
      className="group flex items-center gap-2 text-[14px] font-semibold tracking-[-0.015em] text-fg no-underline hover:no-underline"
      to="/"
      onClick={onClick}
    >
      <BrandMark className="size-6" />
      <span>{branding.name}</span>
    </Link>
  );
}

function NodeStatusCard({ onClick }: { onClick?: () => void }) {
  const dashboard = useDashboard();
  const summary = dashboard.data?.summary;

  const dotClass = !summary
    ? "bg-faint"
    : summary.memory_bar_percent >= 90
      ? "bg-red"
      : summary.memory_bar_percent >= 80
        ? "bg-amber"
        : "bg-green";

  const title = !summary
    ? "View node health"
    : `${summary.memory_used} of ${summary.memory_total} RAM used (${summary.memory_percent})`;

  return (
    <Tooltip content={title} side="bottom" className="w-full">
      <Link
        to="/"
        onClick={onClick}
        className="flex w-full items-center justify-between gap-2 rounded-card border border-border bg-surface px-3 py-2 text-[13px] text-fg no-underline transition-colors duration-150 ease-quiet hover:border-border-strong hover:no-underline"
      >
        <span className="flex min-w-0 items-center gap-2 text-muted">
          <span className={`size-2 shrink-0 rounded-full ${dotClass}`} aria-hidden="true" />
          <span className="truncate font-medium">Node RAM</span>
        </span>
        <span className="shrink-0 font-mono text-[12px] font-semibold tabular-nums text-fg">
          {summary?.memory_percent ?? "—"}
        </span>
      </Link>
    </Tooltip>
  );
}

export function Shell({ children }: { children: React.ReactNode }) {
  return (
    <UnsavedDialogProvider>
      <SheetHeaderProvider>
        <ShellLayout>{children}</ShellLayout>
      </SheetHeaderProvider>
    </UnsavedDialogProvider>
  );
}

function ShellLayout({ children }: { children: React.ReactNode }) {
  const session = useSession();
  const dashboard = useDashboard();
  const failedCount = dashboard.data?.summary?.failed ?? 0;
  useEventStream(Boolean(session.data));
  const slots = useSheetHeaderSlots();
  const isDesktop = useIsDesktop();
  const { light, toggle } = useTheme();
  const [menuOpen, setMenuOpen] = useState(false);
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const canOperate = session.data?.can_operate ?? false;
  const canAdminister = session.data?.can_administer ?? false;
  const closeMenu = () => setMenuOpen(false);

  const routeChrome = resolveRouteChrome(pathname);
  const RouteIcon = routeChrome.icon;

  const configItems = [
    ...(canOperate ? [{ to: "/spec", label: "Manifest", icon: FileCode }] : []),
    ...(canAdminister
      ? [
          { to: "/admin/github", label: "GitHub", icon: GitBranch },
          { to: "/admin/registries", label: "Registries", icon: Package },
          { to: "/admin/settings", label: "Settings", icon: SlidersHorizontal },
        ]
      : []),
  ];

  const accessItems = canAdminister
    ? [
        { to: "/admin/users", label: "Users", icon: Users },
        { to: "/admin/audit", label: "Audit log", icon: Scroll },
      ]
    : [];

  useEffect(() => {
    setMenuOpen(false);
  }, [pathname]);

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
    <div className="fixed inset-0 grid grid-cols-[236px_minmax(0,1fr)] grid-rows-[minmax(0,1fr)] overflow-hidden bg-bg [@media(max-width:820px)]:static [@media(max-width:820px)]:flex [@media(max-width:820px)]:min-h-screen [@media(max-width:820px)]:flex-col [@media(max-width:820px)]:overflow-visible">
      <a
        href="#main-content"
        className="sr-only focus:not-sr-only focus:fixed focus:left-3 focus:top-3 focus:z-50 focus:rounded-control focus:border focus:border-border-strong focus:bg-surface focus:px-3 focus:py-2 focus:text-[13px] focus:font-medium focus:text-fg focus:shadow-pop"
      >
        Skip to content
      </a>
      {/* Mobile top bar */}
      <header
        className={`sticky top-0 z-40 hidden h-14 shrink-0 items-center justify-between border-b border-border px-4 [@media(max-width:820px)]:flex ${
          menuOpen ? "bg-bg" : "bg-bg/95 backdrop-blur-sm"
        }`}
      >
        <BrandLink onClick={closeMenu} />
        <div className="flex items-center gap-2">
          <CommandPalette compact enableShortcut={!isDesktop} className="size-11 rounded-control border border-border bg-surface text-fg" />
          <Button
            type="button"
            variant="default"
            size="icon"
            className="size-11 rounded-control text-fg"
            aria-expanded={menuOpen}
            aria-controls="shell-nav"
            aria-label={menuOpen ? "Close menu" : "Open menu"}
            onClick={() => setMenuOpen((open) => !open)}
          >
            {menuOpen ? <X className="size-4" aria-hidden="true" /> : <List className="size-4" aria-hidden="true" />}
          </Button>
        </div>
      </header>

      {/* Left rail (borderless on warm bg) */}
      <aside
        id="shell-nav"
        className={`flex h-full min-h-0 flex-col bg-bg [@media(max-width:820px)]:fixed [@media(max-width:820px)]:inset-x-0 [@media(max-width:820px)]:bottom-0 [@media(max-width:820px)]:top-14 [@media(max-width:820px)]:z-30 [@media(max-width:820px)]:h-auto [@media(max-width:820px)]:transition-[opacity,transform,visibility] [@media(max-width:820px)]:duration-150 [@media(max-width:820px)]:ease-quiet ${
          menuOpen
            ? "[@media(max-width:820px)]:visible [@media(max-width:820px)]:translate-y-0 [@media(max-width:820px)]:opacity-100"
            : "[@media(max-width:820px)]:pointer-events-none [@media(max-width:820px)]:invisible [@media(max-width:820px)]:-translate-y-1 [@media(max-width:820px)]:opacity-0"
        }`}
      >
        <div className="flex h-12 shrink-0 items-center justify-between gap-2 px-3.5 [@media(max-width:820px)]:hidden">
          <BrandLink />
          <div className="flex items-center gap-1.5">
            <CommandPalette compact enableShortcut={isDesktop} />
            <ThemeToggle
              light={light}
              onToggle={toggle}
              className="size-7 rounded-full border border-border bg-surface hover:border-border-strong"
            />
          </div>
        </div>

        {session.data ? (
          <div className="px-3 pb-2.5 [@media(max-width:820px)]:px-4 [@media(max-width:820px)]:pt-3">
            <NodeStatusCard onClick={closeMenu} />
          </div>
        ) : null}

        <div className="flex-1 overflow-y-auto px-3 py-1.5 [@media(max-width:820px)]:px-4 [@media(max-width:820px)]:py-2">
          <nav aria-label="Primary" className="flex flex-col gap-0.5">
            {PRIMARY_NAV.map((item) => (
              <Link
                key={item.to}
                className={navLink}
                to={item.to}
                onClick={closeMenu}
                activeOptions={{ exact: true }}
                activeProps={activeNavProps}
              >
                <span className="flex min-w-0 items-center gap-2.5">
                  <item.icon aria-hidden="true" className="size-4 shrink-0" />
                  <span className="truncate">{item.label}</span>
                </span>
                {item.to === "/apps" && failedCount > 0 ? (
                  <Tooltip content={`${failedCount} failed`} side="top" className="ml-auto">
                    <span
                      className="inline-flex h-5 min-w-5 shrink-0 items-center justify-center rounded-full border border-red-border bg-red-soft px-1.5 font-mono text-[11px] font-medium tabular-nums text-red"
                    >
                      {failedCount}
                    </span>
                  </Tooltip>
                ) : null}
              </Link>
            ))}
          </nav>

          {configItems.length > 0 ? (
            <nav aria-label="Config" className="mt-3 flex flex-col gap-0.5 border-t border-border pt-3">
              <div className="px-2.5 pb-1 text-[11px] font-medium text-faint [@media(max-width:820px)]:px-3">
                Config
              </div>
              {configItems.map((item) => (
                <Link
                  key={item.to}
                  className={navLink}
                  to={item.to}
                  onClick={closeMenu}
                  activeOptions={{ exact: true }}
                  activeProps={activeNavProps}
                >
                  <item.icon aria-hidden="true" className="size-4 shrink-0" />
                  {item.label}
                </Link>
              ))}
            </nav>
          ) : null}

          {accessItems.length > 0 ? (
            <nav aria-label="Access" className="mt-3 flex flex-col gap-0.5 border-t border-border pt-3">
              <div className="px-2.5 pb-1 text-[11px] font-medium text-faint [@media(max-width:820px)]:px-3">
                Access
              </div>
              {accessItems.map((item) => (
                <Link
                  key={item.to}
                  className={navLink}
                  to={item.to}
                  onClick={closeMenu}
                  activeOptions={{ exact: true }}
                  activeProps={activeNavProps}
                >
                  <item.icon aria-hidden="true" className="size-4 shrink-0" />
                  {item.label}
                </Link>
              ))}
            </nav>
          ) : null}
        </div>

        <div className="mt-auto flex items-center gap-2 border-t border-border px-3.5 py-2.5 [@media(max-width:820px)]:px-4 [@media(max-width:820px)]:py-3">
          <div className="flex min-w-0 items-center gap-2">
            <span
              className="grid size-6 shrink-0 place-items-center rounded-full bg-surface-3 text-[11px] font-semibold text-fg-2 [@media(max-width:820px)]:size-7 [@media(max-width:820px)]:text-[12px]"
              aria-hidden="true"
            >
              {session.data?.user.slice(0, 1).toUpperCase() ?? ""}
            </span>
            <span className="truncate text-[13px] text-fg-2 [@media(max-width:820px)]:font-medium [@media(max-width:820px)]:text-fg">
              {session.data?.user ?? ""}
            </span>
          </div>
          <div className="ml-auto flex items-center gap-1.5">
            <ThemeToggle
              light={light}
              onToggle={toggle}
              className="hidden size-11 rounded-control border border-border bg-surface hover:border-border-strong [@media(max-width:820px)]:inline-flex"
            />
            <SignOutButton className="[@media(max-width:820px)]:size-11 [@media(max-width:820px)]:rounded-control [@media(max-width:820px)]:border [@media(max-width:820px)]:border-border [@media(max-width:820px)]:bg-surface" />
          </div>
        </div>
      </aside>

      {/* Right inset rounded application sheet */}
      <div className="flex min-h-0 min-w-0 flex-1 flex-col p-2 pl-0 [@media(max-width:820px)]:p-0">
        <div className="flex min-h-0 flex-1 flex-col overflow-hidden rounded-sheet border border-border bg-surface [@media(max-width:820px)]:min-h-[calc(100dvh-3.5rem)] [@media(max-width:820px)]:rounded-none [@media(max-width:820px)]:border-0">
          <div className="flex h-12 shrink-0 items-center justify-between gap-3 border-b border-border bg-surface px-5 [@media(max-width:820px)]:hidden">
            <div className="flex min-w-0 items-center gap-2 text-[13px] font-medium text-fg">
              <RouteIcon className="size-4 shrink-0 text-muted" aria-hidden="true" />
              {slots?.hasCustomBreadcrumb ? null : <span className="truncate">{routeChrome.label}</span>}
              <div ref={slots?.setBreadcrumbSlot} className="min-w-0" />
            </div>
            <div ref={slots?.setActionsSlot} className="flex shrink-0 items-center gap-2" />
          </div>

          <main
            id="main-content"
            tabIndex={-1}
            className="sheet-scroll flex min-h-0 min-w-0 flex-1 flex-col overflow-y-auto px-5 pb-8 pt-6 focus:outline-none sm:px-8 sm:pb-8 sm:pt-7 [@media(max-width:820px)]:overflow-visible [@media(max-width:820px)]:px-4 [@media(max-width:820px)]:pb-6 [@media(max-width:820px)]:pt-5"
          >
            <div className="mx-auto flex w-full max-w-[1160px] grow shrink-0 flex-col">{children}</div>
          </main>
        </div>
      </div>
    </div>
  );
}
