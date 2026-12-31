import { Plus } from "@phosphor-icons/react";
import { useState } from "react";

const FAQS = [
  {
    q: "How do Nix builds work?",
    a: "Export your app using platformd.lib.mkProject in flake.nix, test it locally with nix run .#dev, and push to GitHub. On webhook push, platformd runs nix build, imports the image directly into local rootless Podman (no external container registry needed), streams build logs live over SSE, and runs automatic Nix garbage collection.",
  },
  {
    q: "How does sleep and wake work?",
    a: "Idle web apps first enter a warm cgroup freeze for instant thaw on the next request. After a longer idle timeout, platformd stops the container behind systemd socket activation to free RAM and wakes it cleanly on incoming HTTP traffic.",
  },
  {
    q: "How do I deploy apps?",
    a: "Connect a GitHub repository with a Nix flake, use the Deploy Wizard (including Docker Compose import), or edit the Manifest (apps.yaml) directly. Web apps are auto-routed with zero manual host-port assignment.",
  },
  {
    q: "What runs under the hood?",
    a: "A single Rust daemon reconciles your desired state into rootless Podman quadlets managed by systemd, with nginx handling HTTPS routing, custom domains, and the console itself.",
  },
  {
    q: "Do I need Kubernetes or an external database?",
    a: "No. Everything lives on one machine with local JSON state and file-backed configuration. There is no cluster control plane or separate database required to run platformd.",
  },
  {
    q: "How are backups handled?",
    a: "You can schedule daily local volume archives per workload with a configurable hour and retention count, or trigger an on-demand backup and restore directly from the console.",
  },
  {
    q: "Who can sign in to the console?",
    a: "Accounts use role-based access (viewer, operator, and owner). Viewers inspect status and logs, operators deploy and edit apps, and owners manage users, registries, GitHub App webhooks, and live runtime Settings directly from the web UI without SSH.",
  },
] as const;

export function FaqSection() {
  const [openIndex, setOpenIndex] = useState<number | null>(null);

  return (
    <section className="px-5 py-12 sm:px-10 md:border-t md:border-border/80 md:py-24">
      <h2 className="m-0 text-center text-[32px] font-semibold leading-[1.08] tracking-[-0.03em] text-fg sm:text-[40px]">
        Frequently
        <br />
        Asked Questions
      </h2>

      <div className="mx-auto mt-12 max-w-[680px] divide-y divide-border overflow-hidden rounded-2xl border border-border bg-surface">
        {FAQS.map((item, idx) => {
          const isOpen = openIndex === idx;
          const panelId = `faq-panel-${idx}`;
          return (
            <div key={item.q}>
              <button
                type="button"
                aria-expanded={isOpen}
                aria-controls={panelId}
                onClick={() => setOpenIndex((curr) => (curr === idx ? null : idx))}
                className="flex w-full cursor-pointer items-center justify-between gap-4 px-5 py-4 text-left text-[14px] font-semibold tracking-[-0.01em] text-fg transition-colors hover:bg-surface-2/60 sm:px-6"
              >
                <span>{item.q}</span>
                <Plus
                  className={`size-4 shrink-0 text-muted transition-transform duration-200 ${
                    isOpen ? "rotate-45 text-fg" : ""
                  }`}
                  aria-hidden="true"
                />
              </button>
              <div
                id={panelId}
                aria-hidden={!isOpen}
                className={`grid transition-[grid-template-rows,opacity] duration-[260ms] ease-[cubic-bezier(0.16,1,0.3,1)] ${
                  isOpen ? "grid-rows-[1fr] opacity-100" : "grid-rows-[0fr] opacity-0"
                }`}
              >
                <div className="overflow-hidden">
                  <div className="px-5 pb-5 pr-12 text-[13.5px] leading-[1.6] text-muted sm:px-6">{item.a}</div>
                </div>
              </div>
            </div>
          );
        })}
      </div>
    </section>
  );
}
