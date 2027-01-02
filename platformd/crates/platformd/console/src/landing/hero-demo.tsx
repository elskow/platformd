import { Pause, Play } from "@phosphor-icons/react";
import { useEffect, useRef, useState } from "react";

import demoAppsPoster from "@/assets/demos/demo-apps.png";
import demoAppsVideo from "@/assets/demos/demo-apps.webm";
import demoBackupsPoster from "@/assets/demos/demo-backups.png";
import demoBackupsVideo from "@/assets/demos/demo-backups.webm";
import demoWakingPoster from "@/assets/demos/demo-waking.png";
import demoWakingVideo from "@/assets/demos/demo-waking.webm";

import { Tooltip } from "@/components/ui/tooltip";
import { PeekingBuddy } from "./peeking-buddy";

export type DemoTab = "apps" | "waking" | "backups";

const DEMOS: Record<DemoTab, { url: string; video: string; poster: string; alt: string }> = {
  apps: {
    url: "console.example.com/apps",
    video: demoAppsVideo,
    poster: demoAppsPoster,
    alt: "Real platformd Console Apps view filtering repositories, opening resource limits, and queuing a sync",
  },
  waking: {
    url: "docs.example.com",
    video: demoWakingVideo,
    poster: demoWakingPoster,
    alt: "Real platformd waking page showing the 3D particle lattice and progress bar while starting a sleeping app",
  },
  backups: {
    url: "console.example.com/backups",
    video: demoBackupsVideo,
    poster: demoBackupsPoster,
    alt: "Real platformd Console Backups view triggering an on-demand volume archive",
  },
};

export function HeroDemo({ activeTab }: { activeTab: DemoTab }) {
  const videoRef = useRef<HTMLVideoElement>(null);
  const [reducedMotion, setReducedMotion] = useState(false);
  const [paused, setPaused] = useState(false);

  const demo = DEMOS[activeTab];

  useEffect(() => {
    const mq = window.matchMedia("(prefers-reduced-motion: reduce)");
    const sync = () => {
      setReducedMotion(mq.matches);
      if (mq.matches) setPaused(true);
    };
    sync();
    mq.addEventListener("change", sync);
    return () => mq.removeEventListener("change", sync);
  }, []);

  useEffect(() => {
    const el = videoRef.current;
    if (!el) return;
    if (paused || reducedMotion) {
      el.pause();
    } else {
      void el.play().catch(() => {});
    }
  }, [activeTab, paused, reducedMotion]);

  const togglePlay = () => {
    setPaused((prev) => !prev);
  };

  return (
    <div className="relative mx-auto w-full max-w-[880px]">
      {/* Daemon Buddy playfully peeking over the top-right bezel of the real app frame */}
      <PeekingBuddy
        activeTab={activeTab}
        className="pointer-events-auto absolute -top-[47px] right-4 z-20 w-[92px] sm:-top-[60px] sm:right-8 sm:w-[118px]"
      />

      {/* Dark-Bezeled Real Console Recording Frame */}
      <div className="overflow-hidden rounded-t-[18px] border-[5px] border-b-0 border-[#141412] bg-[#0c0c0b] text-[#f4f3ef] shadow-[0_28px_76px_-22px_rgba(0,0,0,0.48)] sm:rounded-t-[20px] sm:border-[6px] sm:border-b-0">
        {/* Compact Browser Chrome Bar */}
        <div className="flex h-9 items-center justify-between gap-3 border-b border-white/[0.08] bg-[#141412] px-3.5 sm:px-4">
          <div className="flex shrink-0 items-center gap-1.5" aria-hidden="true">
            <span className="size-2.5 rounded-full bg-white/15" />
            <span className="size-2.5 rounded-full bg-white/15" />
            <span className="size-2.5 rounded-full bg-white/15" />
          </div>

          <div
            key={activeTab}
            className="pd-demo-enter mx-auto max-w-[260px] truncate rounded-full border border-white/[0.08] bg-white/[0.04] px-3 py-0.5 font-mono text-[11px] text-[#98968e]"
          >
            {demo.url}
          </div>

          <Tooltip content={paused ? "Play recording" : "Pause recording"} side="bottom">
            <button
              type="button"
              onClick={togglePlay}
              aria-label={paused ? "Play recording" : "Pause recording"}
              className="grid size-8 shrink-0 cursor-pointer place-items-center rounded-full text-[#9f9d95] transition-colors hover:bg-white/[0.08] hover:text-[#f4f3ef] [@media(max-width:820px)]:size-10"
            >
              {paused ? (
                <Play className="size-3.5 translate-x-[1px]" weight="fill" aria-hidden="true" />
              ) : (
                <Pause className="size-3.5" weight="fill" aria-hidden="true" />
              )}
            </button>
          </Tooltip>
        </div>

        {/* Real Looping WebM Console Recording */}
        <div key={activeTab} className="pd-demo-enter bg-[#0c0c0b]">
          <video
            ref={videoRef}
            src={demo.video}
            poster={demo.poster}
            aria-label={demo.alt}
            autoPlay={!reducedMotion && !paused}
            loop
            muted
            playsInline
            preload="metadata"
            className="block aspect-[1120/680] w-full bg-[#0c0c0b] object-cover object-top"
          />
        </div>
      </div>
    </div>
  );
}
