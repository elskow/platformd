import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig, type Plugin } from "vite";

const root = path.dirname(fileURLToPath(import.meta.url));
const consolePort = Number(process.env.PLATFORMD_CONSOLE_PORT ?? 8810);
const apiTarget = process.env.PLATFORMD_API_URL ?? "http://127.0.0.1:8811";

const authPages: Plugin = {
  name: "auth-pages",
  configureServer(server) {
    server.middlewares.use((request, _response, next) => {
      const [pathname = "", query] = (request.url ?? "").split("?", 2);
      if (["/auth/login", "/auth/setup", "/auth/register"].includes(pathname)) {
        request.url = `/auth.html${query ? `?${query}` : ""}`;
      } else if (pathname === "/landing") {
        request.url = `/landing.html${query ? `?${query}` : ""}`;
      }
      next();
    });
  },
};

export default defineConfig({
  plugins: [authPages, react(), tailwindcss()],
  resolve: { alias: { "@": path.join(root, "src") } },
  server: {
    host: "127.0.0.1",
    port: consolePort,
    strictPort: true,
    proxy: {
      "/api": { target: apiTarget, changeOrigin: false },
    },
  },
  base: "/",
  build: {
    outDir: "dist",
    emptyOutDir: true,
    assetsDir: "assets",
    sourcemap: false,
    rollupOptions: {
      input: {
        index: "index.html",
        auth: "auth.html",
        landing: "landing.html",
      },
      output: {
        entryFileNames: "assets/[name]-[hash].js",
        chunkFileNames: "assets/[name]-[hash].js",
        assetFileNames: "assets/[name]-[hash][extname]",
      },
    },
  },
});
