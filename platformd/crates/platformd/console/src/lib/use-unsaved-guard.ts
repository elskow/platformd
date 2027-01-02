import { useBlocker } from "@tanstack/react-router";
import { useEffect, type RefObject } from "react";

import { useUnsavedDialogPrompt } from "@/components/unsaved-dialog";

export function useUnsavedGuard(
  dirty: boolean,
  message = "You have unsaved changes. Leave without saving?",
  bypassRef?: RefObject<boolean>,
) {
  const dialog = useUnsavedDialogPrompt();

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

  const blocker = useBlocker({
    shouldBlockFn: () => Boolean(dirty && !bypassRef?.current),
    enableBeforeUnload: false,
    withResolver: true,
  });

  useEffect(() => {
    if (blocker.status !== "blocked") return;
    if (!dialog) {
      if (window.confirm(message)) blocker.proceed();
      else blocker.reset();
      return;
    }
    dialog.openPrompt({
      message,
      onProceed: () => blocker.proceed(),
      onStay: () => blocker.reset(),
    });
    return () => {
      dialog.closePrompt();
    };
  }, [blocker, dialog, message]);
}
