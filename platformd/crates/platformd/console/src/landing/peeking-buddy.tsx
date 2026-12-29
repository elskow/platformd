import { useEffect, useRef, useState } from "react";

import type { DemoTab } from "./hero-demo";

const BEZEL_EASE = "cubic-bezier(0.34, 1.56, 0.64, 1)";

export function PeekingBuddy({ activeTab, className = "" }: { activeTab: DemoTab; className?: string }) {
  const buttonRef = useRef<HTMLButtonElement>(null);
  const rafRef = useRef<number | null>(null);
  const prevTabRef = useRef<DemoTab>(activeTab);
  const waveTimerRef = useRef<number | null>(null);

  const [asleep, setAsleep] = useState(false);
  const [hovered, setHovered] = useState(false);
  const [inView, setInView] = useState(true);
  const [reducedMotion, setReducedMotion] = useState(false);
  const [waving, setWaving] = useState(false);
  const [waveKey, setWaveKey] = useState(0);
  const [gaze, setGaze] = useState({ x: 0, y: 0 });

  const triggerWave = () => {
    setWaving(true);
    setWaveKey((k) => k + 1);
    if (waveTimerRef.current !== null) window.clearTimeout(waveTimerRef.current);
    waveTimerRef.current = window.setTimeout(() => {
      setWaving(false);
      waveTimerRef.current = null;
    }, 700);
  };

  useEffect(() => {
    const mq = window.matchMedia("(prefers-reduced-motion: reduce)");
    const sync = () => setReducedMotion(mq.matches);
    sync();
    mq.addEventListener("change", sync);
    return () => {
      mq.removeEventListener("change", sync);
      if (waveTimerRef.current !== null) window.clearTimeout(waveTimerRef.current);
    };
  }, []);

  useEffect(() => {
    const el = buttonRef.current;
    if (!el || typeof IntersectionObserver === "undefined") return;
    const observer = new IntersectionObserver(
      (entries) => {
        const entry = entries[0];
        if (entry) setInView(entry.isIntersecting);
      },
      { threshold: 0.1 },
    );
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  // React to demo tab switches: wake up if asleep, glance down & wave
  useEffect(() => {
    if (prevTabRef.current === activeTab) return;
    prevTabRef.current = activeTab;
    setAsleep(false);
    if (!reducedMotion) {
      setGaze({ x: -1.4, y: 2.1 });
      triggerWave();
      const reset = window.setTimeout(() => setGaze({ x: 0, y: 0 }), 750);
      return () => window.clearTimeout(reset);
    }
  }, [activeTab, reducedMotion]);

  // Subtle pointer eye tracking while awake, visible, and motion is allowed
  useEffect(() => {
    if (asleep || !inView || reducedMotion) {
      setGaze({ x: 0, y: 0 });
      return;
    }

    const onMove = (event: PointerEvent) => {
      if (rafRef.current !== null) return;
      const clientX = event.clientX;
      const clientY = event.clientY;
      rafRef.current = window.requestAnimationFrame(() => {
        rafRef.current = null;
        const el = buttonRef.current;
        if (!el) return;
        const rect = el.getBoundingClientRect();
        const cx = rect.left + rect.width * 0.46;
        const cy = rect.top + rect.height * 0.62;
        const dx = clientX - cx;
        const dy = clientY - cy;
        const dist = Math.hypot(dx, dy) || 1;
        const reach = Math.min(dist / 260, 1);
        setGaze({
          x: (dx / dist) * 3.5 * reach,
          y: (dy / dist) * 2.2 * reach,
        });
      });
    };

    const onLeave = () => setGaze({ x: 0, y: 0 });

    window.addEventListener("pointermove", onMove, { passive: true });
    document.addEventListener("pointerleave", onLeave);
    return () => {
      window.removeEventListener("pointermove", onMove);
      document.removeEventListener("pointerleave", onLeave);
      if (rafRef.current !== null) {
        window.cancelAnimationFrame(rafRef.current);
        rafRef.current = null;
      }
    };
  }, [asleep, inView, reducedMotion]);

  const handleToggleSleep = () => {
    setAsleep((prev) => {
      const next = !prev;
      if (!next && !reducedMotion) {
        triggerWave();
      } else {
        setWaving(false);
      }
      return next;
    });
  };

  const handleMouseEnter = () => {
    setHovered(true);
    if (!asleep && !reducedMotion) {
      triggerWave();
    }
  };

  const bodyTranslateY = asleep ? 12 : hovered ? -3 : 0;

  return (
    <button
      ref={buttonRef}
      type="button"
      aria-pressed={asleep}
      aria-label={asleep ? "Wake platformd mascot" : "Put platformd mascot to sleep"}
      onClick={handleToggleSleep}
      onMouseEnter={handleMouseEnter}
      onMouseLeave={() => setHovered(false)}
      className={`pointer-events-auto cursor-pointer select-none appearance-none rounded-xl border-0 bg-transparent p-0 focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-fg ${className}`}
    >
      <span
        className="block pd-buddy-pop"
        style={{ animationDelay: "260ms" }}
      >
        <svg
          xmlns="http://www.w3.org/2000/svg"
          viewBox="0 0 156 88"
          fill="none"
          aria-hidden="true"
          focusable="false"
          className="block h-auto w-full overflow-visible"
        >
          <defs>
            <linearGradient id="pd-peek-shell" gradientUnits="userSpaceOnUse" x1="0" y1="16" x2="0" y2="86">
              <stop offset="0%" className="[stop-color:#2b2b27] dark:[stop-color:#faf9f5]" />
              <stop offset="100%" className="[stop-color:#141412] dark:[stop-color:#e2dfd7]" />
            </linearGradient>
            <linearGradient id="pd-peek-horn" x1="0" y1="0" x2="0.4" y2="1">
              <stop offset="0%" stopColor="#fdba74" />
              <stop offset="50%" stopColor="#fb923c" />
              <stop offset="100%" stopColor="#ea580c" />
            </linearGradient>
            <clipPath id="pd-peek-bezel-clip">
              <rect x="-30" y="-44" width="220" height="124" />
            </clipPath>
          </defs>

          {/* Body, horns, and peace-sign arm clipped cleanly flush with the browser bezel top edge (y = 80) */}
          <g clipPath="url(#pd-peek-bezel-clip)">
            <g
              style={{
                transform: `translateY(${bodyTranslateY}px)`,
                transition: `transform 360ms ${BEZEL_EASE}`,
              }}
            >
              <g className={asleep ? "" : `pd-buddy-breathe ${!inView ? "pd-paused" : ""}`}>
                {/* Right cheeky Peace-Sign arm emerging from behind the right cheek */}
                <g
                  style={{
                    transformOrigin: "106px 60px",
                    transform: asleep ? "rotate(52deg) translateY(12px)" : "rotate(0deg) translateY(0px)",
                    opacity: asleep ? 0 : 1,
                    transition: `transform 320ms ${BEZEL_EASE}, opacity 200ms ease`,
                  }}
                >
                  <g key={waveKey} className={waving && !asleep ? "pd-buddy-wave" : ""}>
                    <path
                      d="M 106 60 C 122 60, 130 50, 133 36"
                      stroke="none"
                      className="stroke-[#111110] dark:stroke-[#57554e]"
                      strokeWidth="12.5"
                      strokeLinecap="round"
                    />
                    <g
                      transform="translate(133, 36) rotate(12)"
                      className="fill-[#111110] dark:fill-[#57554e]"
                      stroke="none"
                    >
                      <ellipse cx="0" cy="-2" rx="7.5" ry="6.8" />
                      <rect x="-6.2" y="-19.5" width="4.6" height="14.5" rx="2.3" transform="rotate(-17 -4 -7)" />
                      <rect x="0.8" y="-20.5" width="4.6" height="15.5" rx="2.3" transform="rotate(14 3 -7)" />
                    </g>

                    <path
                      d="M 106 60 C 122 60, 130 50, 133 36"
                      stroke="url(#pd-peek-shell)"
                      strokeWidth="9.5"
                      strokeLinecap="round"
                    />
                    <g transform="translate(133, 36) rotate(12)" fill="url(#pd-peek-shell)">
                      <ellipse cx="0" cy="-2" rx="6" ry="5.5" />
                      <rect x="-5.4" y="-18.5" width="3.2" height="13.5" rx="1.6" transform="rotate(-17 -4 -7)" />
                      <rect x="1.4" y="-19.5" width="3.2" height="14.5" rx="1.6" transform="rotate(14 3 -7)" />
                      <circle cx="4.8" cy="-4.5" r="2.2" />
                      <circle cx="6.2" cy="-2" r="2" />
                    </g>
                  </g>
                </g>

                {/* Curved tangerine horns */}
                <path d="M 48 36 C 35 26, 36 10, 48 5 C 54 15, 60 23, 68 28 Z" fill="url(#pd-peek-horn)" stroke="#c2410c" strokeWidth="1" strokeOpacity="0.4" />
                <path d="M 96 36 C 109 26, 108 10, 96 5 C 90 15, 84 23, 76 28 Z" fill="url(#pd-peek-horn)" stroke="#c2410c" strokeWidth="1" strokeOpacity="0.4" />
                <path d="M 48 11 C 43 16, 43 23, 46 28" stroke="#ffedd5" strokeWidth="2.2" strokeLinecap="round" opacity="0.55" />
                <path d="M 96 11 C 101 16, 101 23, 98 28" stroke="#ffedd5" strokeWidth="2.2" strokeLinecap="round" opacity="0.55" />

                {/* Peeking upper rounded shell */}
                <rect x="26" y="24" width="92" height="64" rx="26" fill="url(#pd-peek-shell)" className="stroke-[#111110] stroke-[1.6] dark:stroke-[#57554e]" />
                <line x1="48" y1="29" x2="96" y2="29" stroke="#ffffff" strokeWidth="2" strokeLinecap="round" opacity="0.22" />

                {/* Recessed smoked-glass OLED screen */}
                <rect x="37" y="36" width="70" height="48" rx="15" fill="#0f0f0d" stroke="#2f2e2a" strokeWidth="1.5" />

                {/* Face group with subtle pointer gaze offset */}
                <g
                  style={{
                    transform: `translate(${gaze.x.toFixed(2)}px, ${gaze.y.toFixed(2)}px)`,
                    transition: "transform 160ms cubic-bezier(0.16, 1, 0.3, 1)",
                  }}
                >
                  <circle cx="48" cy="67" r="3" fill="#fb923c" opacity={asleep ? 0.42 : 0.82} />
                  <circle cx="96" cy="67" r="3" fill="#fb923c" opacity={asleep ? 0.42 : 0.82} />

                  {asleep ? (
                    <g>
                      <path d="M 49.5 55.5 C 52.5 61.5, 61.5 61.5, 64.5 55.5" stroke="#6ee7a0" strokeWidth="4.6" strokeLinecap="round" opacity="0.58" fill="none" />
                      <path d="M 79.5 55.5 C 82.5 61.5, 91.5 61.5, 94.5 55.5" stroke="#6ee7a0" strokeWidth="4.6" strokeLinecap="round" opacity="0.58" fill="none" />
                      <path d="M 68 65.5 C 70.5 68, 73.5 68, 76 65.5" stroke="#a8a69e" strokeWidth="3.1" strokeLinecap="round" opacity="0.72" fill="none" />
                    </g>
                  ) : (
                    <g>
                      <g className={`pd-buddy-eye-blink ${!inView ? "pd-paused" : ""}`}>
                        <circle cx="57" cy="57" r="7.5" fill="#6ee7a0" />
                        <circle cx="59.8" cy="54.2" r="2.3" fill="#ffffff" />
                      </g>
                      <path d="M 79 59.5 C 82 51.5, 91 51.5, 94 59.5" stroke="#6ee7a0" strokeWidth="6.4" strokeLinecap="round" fill="none" />
                      <path d="M 66 69.5 C 70 74, 74 74, 78 69.5" stroke="#f4f3ef" strokeWidth="3.8" strokeLinecap="round" fill="none" />
                    </g>
                  )}
                </g>
              </g>
            </g>
          </g>

          {/* Left hand gripping playfully over the top bezel rim */}
          <g transform="translate(36, 80)">
            <rect x="-11" y="-7" width="22" height="13" rx="6.5" fill="url(#pd-peek-shell)" className="stroke-[#111110] stroke-[1.5] dark:stroke-[#57554e]" />
            <line x1="-4" y1="-3" x2="-4" y2="2" stroke="#75736c" strokeWidth="1.4" strokeLinecap="round" opacity="0.55" />
            <line x1="2" y1="-3" x2="2" y2="2" stroke="#75736c" strokeWidth="1.4" strokeLinecap="round" opacity="0.55" />
          </g>

          {/* Matching right resting paw draped on the bezel while napping */}
          <g
            style={{
              opacity: asleep ? 1 : 0,
              transform: asleep ? "translate(108px, 80px) scale(1)" : "translate(108px, 84px) scale(0.82)",
              transition: `transform 260ms ${BEZEL_EASE}, opacity 180ms ease`,
            }}
          >
            <rect x="-11" y="-7" width="22" height="13" rx="6.5" fill="url(#pd-peek-shell)" className="stroke-[#111110] stroke-[1.5] dark:stroke-[#57554e]" />
            <line x1="-2" y1="-3" x2="-2" y2="2" stroke="#75736c" strokeWidth="1.4" strokeLinecap="round" opacity="0.55" />
            <line x1="4" y1="-3" x2="4" y2="2" stroke="#75736c" strokeWidth="1.4" strokeLinecap="round" opacity="0.55" />
          </g>

          {/* Staggered floating Zs while sleeping (hidden under reduced motion via CSS) */}
          {asleep && !reducedMotion ? (
            <g className="font-mono font-semibold" fill="currentColor">
              <text x="116" y="26" fontSize="12" className={`pd-buddy-zzz fill-[#57554e] dark:fill-[#a8a69e] ${!inView ? "pd-paused" : ""}`} style={{ animationDelay: "0s" }}>
                z
              </text>
              <text x="127" y="16" fontSize="15" className={`pd-buddy-zzz fill-[#57554e] dark:fill-[#a8a69e] ${!inView ? "pd-paused" : ""}`} style={{ animationDelay: "0.85s" }}>
                Z
              </text>
              <text x="138" y="6" fontSize="11" className={`pd-buddy-zzz fill-[#57554e] dark:fill-[#a8a69e] ${!inView ? "pd-paused" : ""}`} style={{ animationDelay: "1.7s" }}>
                z
              </text>
            </g>
          ) : null}
        </svg>
      </span>
    </button>
  );
}
