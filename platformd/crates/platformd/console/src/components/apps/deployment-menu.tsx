import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import {
  ArrowsClockwise,
  DotsThree,
  Play,
  SlidersHorizontal,
  Stop,
  TerminalWindow,
  Trash,
} from "@phosphor-icons/react";

import { Button } from "@/components/ui/button";

function MenuItem({
  icon,
  label,
  disabled = false,
  destructive = false,
  onSelect,
}: {
  icon: ReactNode;
  label: string;
  disabled?: boolean;
  destructive?: boolean;
  onSelect: () => void;
}) {
  return (
    <button
      type="button"
      role="menuitem"
      disabled={disabled}
      onClick={onSelect}
      className={`flex w-full cursor-pointer items-center gap-2 rounded-control px-2.5 py-1.5 text-left text-[12.5px] font-medium transition-colors duration-100 disabled:pointer-events-none disabled:cursor-not-allowed disabled:opacity-40 [&_svg]:size-3.5 [&_svg]:shrink-0 ${
        destructive
          ? "text-red hover:bg-red-soft"
          : "text-fg-2 hover:bg-surface-2 hover:text-fg"
      }`}
    >
      {icon}
      <span>{label}</span>
    </button>
  );
}

export function DeploymentMenu({
  name,
  isProject,
  hasBuildLog,
  showBuildLog,
  complete,
  anythingUp,
  total,
  busy,
  onLimits,
  onToggleBuildLog,
  onAction,
  onRemove,
}: {
  name: string;
  isProject: boolean;
  hasBuildLog: boolean;
  showBuildLog: boolean;
  complete: boolean;
  anythingUp: boolean;
  total: number;
  busy: boolean;
  onLimits: () => void;
  onToggleBuildLog: () => void;
  onAction: (action: "start" | "restart" | "stop") => void;
  onRemove: () => void;
}) {
  const [open, setOpen] = useState(false);
  const [position, setPosition] = useState<{ top: number; left: number } | null>(null);
  const triggerRef = useRef<HTMLButtonElement | null>(null);
  const menuRef = useRef<HTMLDivElement | null>(null);

  useLayoutEffect(() => {
    if (!open || !triggerRef.current) return;
    const rect = triggerRef.current.getBoundingClientRect();
    const menuWidth = 176;
    const left = Math.max(8, Math.min(rect.right - menuWidth, window.innerWidth - menuWidth - 8));
    setPosition({ top: rect.bottom + 4, left });
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const close = () => setOpen(false);
    const onPointerDown = (event: MouseEvent) => {
      const target = event.target as Node;
      if (triggerRef.current?.contains(target) || menuRef.current?.contains(target)) return;
      close();
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        close();
        triggerRef.current?.focus();
      }
    };
    document.addEventListener("mousedown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    window.addEventListener("scroll", close, true);
    window.addEventListener("resize", close);
    return () => {
      document.removeEventListener("mousedown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("scroll", close, true);
      window.removeEventListener("resize", close);
    };
  }, [open]);

  const choose = (fn: () => void) => {
    setOpen(false);
    fn();
  };

  return (
    <>
      <Button
        ref={triggerRef}
        type="button"
        variant="ghost"
        size="iconSm"
        aria-haspopup="menu"
        aria-expanded={open}
        aria-label={`More actions for ${name}`}
        onClick={(event) => {
          event.stopPropagation();
          setOpen((value) => !value);
        }}
      >
        <DotsThree weight="bold" aria-hidden="true" className="size-4" />
      </Button>

      {open && position
        ? createPortal(
            <div
              ref={menuRef}
              role="menu"
              aria-label={`Actions for ${name}`}
              style={{ top: position.top, left: position.left, width: 176 }}
              onClick={(event) => event.stopPropagation()}
              className="fixed z-50 rounded-control border border-border bg-surface p-1 shadow-[0_8px_24px_rgba(0,0,0,0.12)]"
            >
              {isProject ? (
                <>
                  <MenuItem
                    icon={<SlidersHorizontal aria-hidden="true" />}
                    label="Limits"
                    onSelect={() => choose(onLimits)}
                  />
                  {hasBuildLog ? (
                    <MenuItem
                      icon={<TerminalWindow aria-hidden="true" />}
                      label={showBuildLog ? "Hide build log" : "Build log"}
                      onSelect={() => choose(onToggleBuildLog)}
                    />
                  ) : null}
                  <div className="my-1 border-t border-border" role="separator" />
                </>
              ) : null}

              <MenuItem
                icon={<Play aria-hidden="true" />}
                label="Start"
                disabled={complete || total === 0 || busy}
                onSelect={() => choose(() => onAction("start"))}
              />
              <MenuItem
                icon={<ArrowsClockwise aria-hidden="true" />}
                label="Restart"
                disabled={!anythingUp || busy}
                onSelect={() => choose(() => onAction("restart"))}
              />
              <MenuItem
                icon={<Stop aria-hidden="true" />}
                label="Stop"
                disabled={!anythingUp || busy}
                onSelect={() => choose(() => onAction("stop"))}
              />

              <div className="my-1 border-t border-border" role="separator" />

              <MenuItem
                icon={<Trash aria-hidden="true" />}
                label="Remove…"
                destructive
                disabled={busy}
                onSelect={() => choose(onRemove)}
              />
            </div>,
            document.body,
          )
        : null}
    </>
  );
}
