import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { api, ApiError, setCsrfToken } from "./api/client";
import { ToastProvider } from "./components/ui/toast";
import { ConsoleRouter } from "./router";
import "./styles/theme.css";

const queryClient = new QueryClient({
  defaultOptions: {
    queries: { staleTime: 5_000, refetchOnWindowFocus: true, retry: 1 },
  },
});

async function boot() {
  const root = createRoot(document.getElementById("root")!);
  try {
    const session = await api.session();
    setCsrfToken(session.csrf);
    queryClient.setQueryData(["session"], session);
  } catch (error) {
    if (error instanceof ApiError && error.status === 401) {
      window.location.assign(
        `/auth/login?next=${encodeURIComponent(window.location.pathname)}`,
      );
      return;
    }
  }
  root.render(
    <StrictMode>
      <QueryClientProvider client={queryClient}>
        <ToastProvider>
          <ConsoleRouter />
        </ToastProvider>
      </QueryClientProvider>
    </StrictMode>,
  );
}

void boot();
