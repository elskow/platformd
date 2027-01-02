import {
  createContext,
  useCallback,
  useContext,
  useMemo,
  useState,
  type ReactNode,
} from "react";

import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";

type UnsavedPrompt = {
  message: string;
  onProceed: () => void;
  onStay: () => void;
};

type UnsavedDialogApi = {
  openPrompt: (prompt: UnsavedPrompt) => void;
  closePrompt: () => void;
};

const UnsavedDialogContext = createContext<UnsavedDialogApi | null>(null);

export function UnsavedDialogProvider({ children }: { children: ReactNode }) {
  const [prompt, setPrompt] = useState<UnsavedPrompt | null>(null);

  const openPrompt = useCallback((next: UnsavedPrompt) => {
    setPrompt(next);
  }, []);

  const closePrompt = useCallback(() => {
    setPrompt(null);
  }, []);

  const handleStay = useCallback(() => {
    setPrompt((current) => {
      current?.onStay();
      return null;
    });
  }, []);

  const handleProceed = useCallback(() => {
    setPrompt((current) => {
      current?.onProceed();
      return null;
    });
  }, []);

  const api = useMemo<UnsavedDialogApi>(
    () => ({ openPrompt, closePrompt }),
    [openPrompt, closePrompt],
  );

  return (
    <UnsavedDialogContext.Provider value={api}>
      {children}
      <AlertDialog
        open={Boolean(prompt)}
        onOpenChange={(next) => {
          if (!next) handleStay();
        }}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Unsaved changes</AlertDialogTitle>
            <AlertDialogDescription>
              {prompt?.message ?? "You have unsaved changes. Leave without saving?"}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel onClick={handleStay}>Stay</AlertDialogCancel>
            <AlertDialogAction onClick={handleProceed}>Leave without saving</AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </UnsavedDialogContext.Provider>
  );
}

export function useUnsavedDialogPrompt(): UnsavedDialogApi | null {
  return useContext(UnsavedDialogContext);
}
