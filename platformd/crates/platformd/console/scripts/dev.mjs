import { spawn } from "node:child_process";
import { unwatchFile, watch, watchFile } from "node:fs";
import { connect } from "node:net";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";

const root = fileURLToPath(new URL("..", import.meta.url));
const workspace = path.resolve(root, "../../..");
const apiPort = Number(process.env.PLATFORMD_API_PORT ?? 8811);
const apiUrl = `http://127.0.0.1:${apiPort}`;
const rustDirs = [
  "crates/platform-domain/src",
  "crates/platform-hpl/src",
  "crates/platform-nginx/src",
  "crates/platformd/src",
  "crates/platformd/examples",
];
const rustFiles = [
  "Cargo.toml",
  "Cargo.lock",
  "crates/platform-domain/Cargo.toml",
  "crates/platform-hpl/Cargo.toml",
  "crates/platform-nginx/Cargo.toml",
  "crates/platformd/Cargo.toml",
  "crates/platformd/build.rs",
];

let api = null;
let server = null;
let closing = false;
let restarting = false;
let viteReady = false;
let restartTimer = null;
let queuedRestart = false;
const watchers = [];

const cargoArgs = [
  "run",
  "--manifest-path",
  "../../../Cargo.toml",
  "-p",
  "platformd",
  "--example",
  "devserve",
];

const portOpen = () =>
  new Promise((resolve) => {
    const socket = connect({ host: "127.0.0.1", port: apiPort });
    socket.setTimeout(500);
    socket.once("connect", () => {
      socket.destroy();
      resolve(true);
    });
    socket.once("timeout", () => {
      socket.destroy();
      resolve(false);
    });
    socket.once("error", () => {
      socket.destroy();
      resolve(false);
    });
  });

const startApi = () => {
  const child = spawn("cargo", cargoArgs, {
    cwd: root,
    env: { ...process.env, PLATFORMD_API_PORT: String(apiPort), PLATFORMD_API_URL: apiUrl },
    stdio: "inherit",
    detached: process.platform !== "win32",
  });
  api = child;
  child.on("error", (error) => {
    if (closing) return;
    console.error(`[dev] platformd API failed: ${error.message}`);
    void close(1);
  });
  child.on("exit", (code) => {
    if (child !== api || closing || restarting) return;
    if (!viteReady) {
      console.error(`[dev] platformd API exited with ${code ?? 1}`);
      void close(code ?? 1);
      return;
    }
    console.error(`[dev] platformd API exited with ${code ?? 1}; waiting for Rust changes`);
  });
};

const stopApi = async () => {
  const child = api;
  api = null;
  if (!child || child.exitCode !== null || child.signalCode !== null) return;
  const signal = (name) => {
    try {
      if (process.platform === "win32" || !child.pid) child.kill(name);
      else process.kill(-child.pid, name);
    } catch {}
  };
  signal("SIGTERM");
  const exited = new Promise((resolve) => {
    child.once("exit", resolve);
    setTimeout(resolve, 3_000);
  });
  await exited;
  if (child.exitCode === null && child.signalCode === null) {
    signal("SIGKILL");
    await new Promise((resolve) => {
      child.once("exit", resolve);
      setTimeout(resolve, 1_000);
    });
  }
};

const waitForApi = async (timeout = 60_000) => {
  const deadline = Date.now() + timeout;
  while (Date.now() < deadline) {
    if (!api) throw new Error("platformd API is not running");
    if (api.exitCode !== null || api.signalCode !== null) {
      throw new Error(`platformd API exited with ${api.exitCode ?? api.signalCode}`);
    }
    if (await portOpen()) return;
    await new Promise((resolve) => setTimeout(resolve, 150));
  }
  throw new Error(`platformd API did not listen on ${apiUrl} within 60s`);
};

const scheduleRestart = () => {
  if (!viteReady || closing) return;
  clearTimeout(restartTimer);
  restartTimer = setTimeout(() => {
    restartTimer = null;
    void restartApi();
  }, 250);
};

const restartApi = async () => {
  if (closing) return;
  if (restarting) {
    queuedRestart = true;
    return;
  }
  restarting = true;
  console.log("[dev] Rust change detected; restarting API");
  await stopApi();
  startApi();
  try {
    await waitForApi();
    console.log("[dev] platformd API ready");
  } catch (error) {
    console.error(`[dev] ${error instanceof Error ? error.message : error}`);
  }
  restarting = false;
  if (queuedRestart) {
    queuedRestart = false;
    scheduleRestart();
  }
};

const watchRust = () => {
  for (const dir of rustDirs) {
    const watcher = watch(path.join(workspace, dir), { recursive: true }, (_event, filename) => {
      const name = filename?.toString() ?? "";
      if (name.endsWith(".rs")) scheduleRestart();
    });
    watchers.push(watcher);
  }
  for (const file of rustFiles) {
    watchFile(path.join(workspace, file), { interval: 500 }, (current, previous) => {
      if (current.mtimeMs !== previous.mtimeMs) scheduleRestart();
    });
  }
};

const close = async (code) => {
  if (closing) return;
  closing = true;
  clearTimeout(restartTimer);
  for (const watcher of watchers) watcher.close();
  for (const file of rustFiles) unwatchFile(path.join(workspace, file));
  if (server) await server.close().catch(() => {});
  await stopApi();
  process.exit(code);
};

process.on("SIGINT", () => void close(0));
process.on("SIGTERM", () => void close(0));

startApi();

try {
  await waitForApi();
  server = await createServer();
  await server.listen();
  server.printUrls();
  viteReady = true;
  watchRust();
  console.log("[dev] Rust sources watched; API restarts on changes");
} catch (error) {
  console.error(error instanceof Error ? error.message : error);
  await close(1);
}
