import {
  Archive,
  Cube,
  GitBranch,
  Globe,
  HardDrive,
  MoonStars,
  Package,
  SlidersHorizontal,
} from "@phosphor-icons/react";

const ITEMS = [
  { icon: Cube, line1: "Single server", line2: "No cluster tax" },
  { icon: MoonStars, line1: "Freeze & sleep", line2: "Wakes on request" },
  { icon: GitBranch, line1: "Nix flake builds", line2: "No registry needed" },
  { icon: Globe, line1: "Zero port config", line2: "Auto-routed HTTPS" },
  { icon: Package, line1: "Rootless Podman", line2: "systemd quadlets" },
  { icon: SlidersHorizontal, line1: "Live web settings", line2: "No SSH required" },
  { icon: Archive, line1: "Scheduled backups", line2: "Local archives" },
  { icon: HardDrive, line1: "Zero lock-in", line2: "Manifest & JSON" },
] as const;

export function UnderTheHood() {
  return (
    <section id="under-the-hood" className="px-5 py-12 sm:px-10 md:border-t md:border-border/80 md:py-24">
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
