import { useBlocker } from "@tanstack/react-router";
import { useEffect, type RefObject } from "react";

export function useUnsavedGuard(
  dirty: boolean,
  message = "You have unsaved changes. Leave without saving?",
  bypassRef?: RefObject<boolean>,
) {
  useEffect(() => {
    if (!dirty) return;
    const onBeforeUnload = (event: BeforeUnloadEvent) => {
      if (bypassRef?.current) return;
      event.preventDefault();
      event.returnValue = "";
    };
    window.addEventListener("beforeunload", onBeforeUnload);
    return () => window.removeEventListener("beforeunload", onBeforeUnload);
  }, [dirty, bypassRef]);

  useBlocker({
    shouldBlockFn: () => {
      if (!dirty || bypassRef?.current) return false;
      return !window.confirm(message);
    },
    enableBeforeUnload: false,
  });
}
