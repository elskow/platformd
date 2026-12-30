import {
  Archive,
  FileCode,
  GitBranch,
  GridFour,
  Package,
  Plus,
  Scroll,
  SlidersHorizontal,
  SquaresFour,
  Users,
  type Icon,
} from "@phosphor-icons/react";
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";

type SheetHeaderContextValue = {
  breadcrumbSlot: HTMLDivElement | null;
  actionsSlot: HTMLDivElement | null;
  setBreadcrumbSlot: (node: HTMLDivElement | null) => void;
  setActionsSlot: (node: HTMLDivElement | null) => void;
  hasCustomBreadcrumb: boolean;
  registerBreadcrumb: () => () => void;
};

const SheetHeaderContext = createContext<SheetHeaderContextValue | null>(null);

export function SheetHeaderProvider({ children }: { children: ReactNode }) {
  const [breadcrumbSlot, setBreadcrumbSlot] = useState<HTMLDivElement | null>(null);
  const [actionsSlot, setActionsSlot] = useState<HTMLDivElement | null>(null);
  const [breadcrumbCount, setBreadcrumbCount] = useState(0);

  const registerBreadcrumb = useCallback(() => {
    setBreadcrumbCount((count) => count + 1);
    return () => {
      setBreadcrumbCount((count) => Math.max(0, count - 1));
    };
  }, []);

  const value = useMemo<SheetHeaderContextValue>(
    () => ({
      breadcrumbSlot,
      actionsSlot,
      setBreadcrumbSlot,
      setActionsSlot,
      hasCustomBreadcrumb: breadcrumbCount > 0,
      registerBreadcrumb,
    }),
    [actionsSlot, breadcrumbCount, breadcrumbSlot, registerBreadcrumb],
  );

  return (
    <SheetHeaderContext.Provider value={value}>
      {children}
    </SheetHeaderContext.Provider>
  );
}

export function useSheetHeaderSlots() {
  return useContext(SheetHeaderContext);
}

export function useIsDesktop(): boolean {
  const [isDesktop, setIsDesktop] = useState(() =>
    typeof window !== "undefined" ? window.matchMedia("(min-width: 821px)").matches : true,
  );

  useEffect(() => {
    if (typeof window === "undefined") return;
    const mq = window.matchMedia("(min-width: 821px)");
    const onChange = (event: MediaQueryListEvent) => setIsDesktop(event.matches);
    setIsDesktop(mq.matches);
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  }, []);

  return isDesktop;
}

export function resolveRouteChrome(pathname: string): { icon: Icon; label: string } {
  if (pathname === "/" || pathname === "/dashboard") {
    return { icon: SquaresFour, label: "Dashboard" };
  }
  if (pathname === "/apps" || pathname.startsWith("/apps/")) {
    return { icon: GridFour, label: "Apps" };
  }
  if (pathname === "/backups") {
    return { icon: Archive, label: "Backups" };
  }
  if (pathname === "/spec") {
    return { icon: FileCode, label: "apps.yaml" };
  }
  if (pathname === "/deployments/new") {
    return { icon: Plus, label: "New deployment" };
  }
  if (pathname === "/projects/new") {
    return { icon: GitBranch, label: "Connect repository" };
  }
  if (pathname.startsWith("/admin/github")) {
    return { icon: GitBranch, label: "GitHub" };
  }
  if (pathname.startsWith("/admin/registries")) {
    return { icon: Package, label: "Registries" };
  }
  if (pathname.startsWith("/admin/settings")) {
    return { icon: SlidersHorizontal, label: "Settings" };
  }
  if (pathname.startsWith("/admin/users")) {
    return { icon: Users, label: "Users" };
  }
  if (pathname.startsWith("/admin/audit")) {
    return { icon: Scroll, label: "Audit log" };
  }
  return { icon: SquaresFour, label: "platformd" };
}
