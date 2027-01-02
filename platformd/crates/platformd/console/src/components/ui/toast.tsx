import { CheckCircle, Info, Warning, X } from "@phosphor-icons/react";
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import { createPortal } from "react-dom";

import { cn } from "@/lib/utils";

export type ToastTone = "success" | "error" | "info";

export type ToastOptions = {
  duration?: number;
  id?: string;
};

type ToastRecord = {
  id: string;
  tone: ToastTone;
  message: string;
  duration: number;
  version: number;
};

type ToastApi = {
  success: (message: string, options?: ToastOptions) => void;
  error: (message: string, options?: ToastOptions) => void;
  info: (message: string, options?: ToastOptions) => void;
  dismiss: (id?: string) => void;
};

const ToastContext = createContext<ToastApi | null>(null);

const TONE_DURATION: Record<ToastTone, number> = {
  success: 4500,
  info: 4500,
  error: 0,
};

const MAX_TOASTS = 3;

let nextToastId = 0;

export function ToastProvider({ children }: { children: ReactNode }) {
  const [toasts, setToasts] = useState<ToastRecord[]>([]);

  const dismiss = useCallback((id?: string) => {
    setToasts((current) => (id ? current.filter((toast) => toast.id !== id) : []));
  }, []);

  const push = useCallback((tone: ToastTone, message: string, options?: ToastOptions) => {
    const text = message.trim();
    if (!text) return;

    const duration = options?.duration ?? TONE_DURATION[tone];

    setToasts((current) => {
      const existing = options?.id
        ? current.find((toast) => toast.id === options.id)
        : current.find((toast) => toast.tone === tone && toast.message === text);

      if (existing) {
        const updated: ToastRecord = {
          ...existing,
          message: text,
          duration,
          version: existing.version + 1,
        };
        return [...current.filter((toast) => toast.id !== existing.id), updated].slice(-MAX_TOASTS);
      }

      const id = options?.id ?? `toast-${++nextToastId}`;
      const next: ToastRecord = { id, tone, message: text, duration, version: 0 };
      return [...current, next].slice(-MAX_TOASTS);
    });
  }, []);

  const api = useMemo<ToastApi>(
    () => ({
      success: (message, options) => push("success", message, options),
      error: (message, options) => push("error", message, options),
      info: (message, options) => push("info", message, options),
      dismiss,
    }),
    [dismiss, push],
  );

  return (
    <ToastContext.Provider value={api}>
      {children}
      <ToastViewport toasts={toasts} onDismiss={dismiss} />
    </ToastContext.Provider>
  );
}

export function useToast(): ToastApi {
  const api = useContext(ToastContext);
  if (!api) {
    throw new Error("useToast must be used within ToastProvider");
  }
  return api;
}

function ToastViewport({ toasts, onDismiss }: { toasts: ToastRecord[]; onDismiss: (id: string) => void }) {
  if (typeof document === "undefined") return null;

  return createPortal(
    <div
      role="region"
      aria-label="Notifications"
      className="toast-viewport pointer-events-none fixed inset-x-3 z-[80] flex flex-col items-stretch gap-2 sm:inset-x-auto sm:right-5 sm:w-[22rem] sm:items-end"
    >
      {toasts.map((toast) => (
        <ToastItem key={toast.id} toast={toast} onDismiss={onDismiss} />
      ))}
    </div>,
    document.body,
  );
}

function ToastItem({ toast, onDismiss }: { toast: ToastRecord; onDismiss: (id: string) => void }) {
  const [paused, setPaused] = useState(false);

  useEffect(() => {
    if (toast.duration <= 0 || paused) return;

    const timer = window.setTimeout(() => onDismiss(toast.id), toast.duration);
    return () => window.clearTimeout(timer);
  }, [onDismiss, paused, toast.duration, toast.id, toast.version]);

  const failed = toast.tone === "error";
  const success = toast.tone === "success";

  return (
    <div
      role={failed ? "alert" : "status"}
      aria-atomic="true"
      onMouseEnter={() => setPaused(true)}
      onMouseLeave={() => setPaused(false)}
      onFocus={() => setPaused(true)}
      onBlur={() => setPaused(false)}
      className={cn(
        "toast-item pointer-events-auto flex w-full items-start gap-2.5 rounded-card border bg-surface px-3.5 py-3 text-[13px] text-fg shadow-pop",
        failed ? "border-red-border" : success ? "border-green-border" : "border-border-strong",
      )}
    >
      {failed ? (
        <Warning aria-hidden="true" className="mt-0.5 size-4 shrink-0 text-red" />
      ) : success ? (
        <CheckCircle aria-hidden="true" className="mt-0.5 size-4 shrink-0 text-green" />
      ) : (
        <Info aria-hidden="true" className="mt-0.5 size-4 shrink-0 text-muted" />
      )}

      <p className="m-0 min-w-0 flex-1 leading-relaxed break-words text-fg-2">{toast.message}</p>

      <button
        type="button"
        aria-label="Dismiss notification"
        onClick={() => onDismiss(toast.id)}
        className="-m-1 grid size-7 shrink-0 cursor-pointer place-items-center rounded-control text-faint transition-colors duration-150 ease-quiet hover:bg-surface-2 hover:text-fg [@media(max-width:820px)]:size-10"
      >
        <X aria-hidden="true" className="size-3" weight="bold" />
      </button>
    </div>
  );
}
