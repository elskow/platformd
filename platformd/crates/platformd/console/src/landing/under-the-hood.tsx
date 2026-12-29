import {
  Archive,
  Cube,
  FileCode,
  GitBranch,
  Globe,
  HardDrive,
  MoonStars,
  Package,
} from "@phosphor-icons/react";

const ITEMS = [
  { icon: Cube, line1: "Single server", line2: "No cluster tax" },
  { icon: MoonStars, line1: "Sleeps idle apps", line2: "Wakes on request" },
  { icon: FileCode, line1: "Declarative", line2: "One apps.yaml" },
  { icon: Package, line1: "Rootless Podman", line2: "systemd quadlets" },
  { icon: Globe, line1: "Managed nginx", line2: "Automatic routes" },
  { icon: GitBranch, line1: "GitHub & Nix", line2: "Flake deploys" },
  { icon: Archive, line1: "Scheduled backups", line2: "Local archives" },
  { icon: HardDrive, line1: "Zero lock-in", line2: "Plain JSON & files" },
] as const;

export function UnderTheHood() {
  return (
    <section id="under-the-hood" className="px-6 py-16 sm:px-10 sm:py-24">
      <h2 className="m-0 text-center text-[32px] font-semibold tracking-[-0.03em] text-fg sm:text-[40px]">
        Under the hood
      </h2>

      <div className="mx-auto mt-14 grid max-w-[760px] grid-cols-2 gap-x-8 gap-y-12 sm:grid-cols-4">
        {ITEMS.map((item) => {
          const Icon = item.icon;
          return (
            <div key={item.line1} className="group flex flex-col items-center text-center">
              <Icon
                className="size-6 text-fg transition-transform duration-200 ease-[cubic-bezier(0.16,1,0.3,1)] group-hover:-translate-y-0.5"
                weight="regular"
                aria-hidden="true"
              />
              <div className="mt-3.5 text-[13.5px] font-medium leading-[1.35] text-fg-2">
                <div>{item.line1}</div>
                <div>{item.line2}</div>
              </div>
            </div>
          );
        })}
      </div>
    </section>
  );
}
