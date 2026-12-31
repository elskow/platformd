import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { api, ApiError, redirectToLogin } from "./api/client";
import { ToastProvider } from "./components/ui/toast";
import { BrandingProvider } from "./lib/branding";
import { ConsoleRouter } from "./router";
import "@fontsource-variable/geist";
import "@fontsource-variable/geist-mono";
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
    queryClient.setQueryData(["session"], session);
  } catch (error) {
    if (error instanceof ApiError && error.status === 401) {
      redirectToLogin();
      return;
    }
  }
  root.render(
    <StrictMode>
      <QueryClientProvider client={queryClient}>
        <BrandingProvider>
          <ToastProvider>
            <ConsoleRouter />
          </ToastProvider>
        </BrandingProvider>
      </QueryClientProvider>
    </StrictMode>,
  );
}

void boot();
