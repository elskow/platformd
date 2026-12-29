import { Plus } from "@phosphor-icons/react";
import { useState } from "react";

const FAQS = [
  {
    q: "How does sleep and wake work?",
    a: "Web apps run behind systemd socket activation and systemd-socket-proxyd. When an app stays idle past its configured timeout, platformd stops the container to free RAM. The next HTTP request holds cleanly at the socket while the container starts back up.",
  },
  {
    q: "What runs under the hood?",
    a: "A single Rust daemon (platformd) reconciles your apps.yaml into rootless Podman quadlets managed by systemd, with nginx handling HTTP routing, custom domains, and the console itself.",
  },
  {
    q: "Do I need Kubernetes or an external database?",
    a: "No. Everything lives on one machine with local JSON state and file-backed configuration. There is no cluster control plane or separate database required to run platformd.",
  },
  {
    q: "How do I deploy apps?",
    a: "Declare containers directly in apps.yaml, use the Deploy Wizard (including docker-compose import), or connect a GitHub App repository whose flake.nix exports your deployment contract.",
  },
  {
    q: "How are backups handled?",
    a: "You can schedule daily local backups per workload with a configurable hour and retention count, or trigger an on-demand backup and restore directly from the console.",
  },
  {
    q: "Who can sign in to the console?",
    a: "Accounts use role-based access (viewer, operator, and owner). Viewers inspect status and logs, operators deploy and edit apps, and owners manage users, registries, and GitHub settings.",
  },
  {
    q: "Where do I sign in?",
    a: "Use the Sign in button above or visit /auth/login directly. Protected console routes like /apps and /dashboard automatically redirect to sign in when you are logged out.",
  },
] as const;

export function FaqSection() {
  const [openIndex, setOpenIndex] = useState<number | null>(null);

  return (
    <section className="border-t border-border/80 px-6 py-16 sm:px-10 sm:py-24">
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
