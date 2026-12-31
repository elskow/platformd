import { Check, Copy } from "@phosphor-icons/react";
import { useEffect, useRef, useState } from "react";

const INIT_CMD = "nix flake init -t github:elskow/platformd";

const FLAKE_SNIPPET = `platformd.lib.mkProject {
  inherit pkgs;
  apps = {
    web = {
      package = myWebApp;
      links = [ "db" ];
      env = [ "SESSION_SECRET" ];
    };
    db = {
      kind = "service";
      image = "docker.io/library/postgres:16@sha256:…";
      port = 5432;
    };
  };
}`;

export function NixWorkflow() {
  const [copied, setCopied] = useState(false);
  const timerRef = useRef<number | null>(null);

  useEffect(() => {
    return () => {
      if (timerRef.current !== null) window.clearTimeout(timerRef.current);
    };
  }, []);

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(INIT_CMD);
      setCopied(true);
      if (timerRef.current !== null) window.clearTimeout(timerRef.current);
      timerRef.current = window.setTimeout(() => {
        timerRef.current = null;
        setCopied(false);
      }, 1600);
    } catch {
      // Clipboard may be unavailable in restricted contexts.
    }
  };

  return (
    <section className="px-5 py-12 sm:px-10 md:border-t md:border-border/80 md:py-24">
      <h2 className="m-0 text-center text-[32px] font-semibold leading-[1.08] tracking-[-0.03em] text-fg sm:text-[40px]">
        Same build locally
        <br />
        and on the server
      </h2>

      <p className="mx-auto mt-3 max-w-[540px] text-center text-[14px] leading-relaxed text-muted">
        Declare your app once with <code className="font-mono text-[13px] text-fg-2">platformd.lib.mkProject</code>.
        Run it locally with Nix, then push to build straight into Podman.
      </p>

      <div className="mx-auto mt-12 grid max-w-[820px] grid-cols-1 gap-4 md:grid-cols-[minmax(0,1.25fr)_minmax(0,1fr)]">
        <div className="overflow-hidden rounded-2xl border border-border bg-surface">
          <div className="flex items-center justify-between gap-2 border-b border-border bg-surface-2/40 px-4 py-2.5">
            <span className="font-mono text-[12px] font-medium text-fg">flake.nix</span>
            <span className="font-mono text-[11px] text-faint">platformd.lib.mkProject</span>
          </div>
          <pre className="sheet-scroll m-0 overflow-x-auto p-4 font-mono text-[12px] leading-[1.65] text-fg-2">
            <code>{FLAKE_SNIPPET}</code>
          </pre>
        </div>

        <div className="flex flex-col gap-4">
          <div className="flex-1 rounded-2xl border border-border bg-surface p-5">
            <h3 className="m-0 text-[13.5px] font-semibold text-fg">1. Verify locally</h3>
            <div className="mt-3 rounded-control border border-border bg-bg px-3 py-2 font-mono text-[12px] text-fg">
              $ nix run .#dev
            </div>
            <p className="m-0 mt-3 text-[13px] leading-relaxed text-muted">
              Boots your app with the exact <code className="font-mono text-[12px] text-fg-2">PORT</code> and{" "}
              <code className="font-mono text-[12px] text-fg-2">DB_HOST</code> environment your server injects — no
              extra CLI required.
            </p>
          </div>

          <div className="flex-1 rounded-2xl border border-border bg-surface p-5">
            <h3 className="m-0 text-[13.5px] font-semibold text-fg">2. Push to deploy</h3>
            <div className="mt-3 rounded-control border border-border bg-bg px-3 py-2 font-mono text-[12px] text-fg">
              $ git push origin main
            </div>
            <p className="m-0 mt-3 text-[13px] leading-relaxed text-muted">
              Evaluates the flake, loads the image directly into rootless Podman with live SSE build logs, and
              auto-routes HTTPS with zero manual ports.
            </p>
          </div>
        </div>
      </div>

      <div className="mx-auto mt-5 flex max-w-[820px] flex-wrap items-center justify-between gap-2 rounded-xl border border-border/80 bg-surface-2/35 px-4 py-2.5 text-[12px]">
        <div className="flex min-w-0 flex-wrap items-center gap-x-2.5 gap-y-1">
          <span className="text-muted">Starter template</span>
          <code className="truncate font-mono text-fg">{INIT_CMD}</code>
        </div>
        <button
          type="button"
          onClick={() => void handleCopy()}
          aria-label="Copy starter template command"
          className="inline-flex shrink-0 cursor-pointer items-center gap-1.5 rounded-control border border-border bg-surface px-2.5 py-1 text-[11.5px] font-medium text-fg-2 transition-colors hover:border-border-strong hover:text-fg"
        >
          {copied ? (
            <Check aria-hidden="true" className="size-3.5 text-green" />
          ) : (
            <Copy aria-hidden="true" className="size-3.5" />
          )}
          <span className={copied ? "text-green" : undefined}>{copied ? "Copied" : "Copy"}</span>
        </button>
      </div>
    </section>
  );
}
