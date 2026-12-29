import { useEffect, useRef, useState } from "react";

import { HeroBuddy } from "./hero-buddy";
import { PodRig } from "./pod-rig";
import { StudioDefs } from "./studio-defs";
import type { AuthMood, BuddyExpression, PodId, SparkBurst } from "./types";

const JACK_COORDS: Record<PodId, { x: number; y: number }> = {
  pod1: { x: 136, y: 308 },
  pod2: { x: 502, y: 260 },
  pod3: { x: 482, y: 320 },
};

function resolveExpression(mood: AuthMood, pokeHappy: boolean): BuddyExpression {
  if (mood.pending) return "happy";
  if (mood.focus === "password" || mood.focus === "confirm") {
    return mood.passwordVisible ? "peeking" : "hiding";
  }
  if (mood.hasError) return "oops";
  if (pokeHappy) return "happy";
  if (mood.focus === "username") return "curious";
  return "idle";
}

export function DaemonAuthScene({ mood }: { mood: AuthMood }) {
  const stageRef = useRef<HTMLDivElement>(null);
  const sparkIdRef = useRef(0);
  const pokeTimerRef = useRef<number | null>(null);
  const sparkTimersRef = useRef<number[]>([]);

  const [awake, setAwake] = useState<Record<PodId, boolean>>({
    pod1: false,
    pod2: true,
    pod3: false,
  });
  const [hops, setHops] = useState<Record<PodId, number>>({ pod1: 0, pod2: 0, pod3: 0 });
  const [pulses, setPulses] = useState<Record<PodId, number>>({ pod1: 0, pod2: 0, pod3: 0 });
  const [heroHop, setHeroHop] = useState(0);
  const [pokeHappy, setPokeHappy] = useState(false);
  const [sparks, setSparks] = useState<SparkBurst[]>([]);

  const expression = resolveExpression(mood, pokeHappy);

  const emitSpark = (pod: PodId) => {
    const id = ++sparkIdRef.current;
    const { x, y } = JACK_COORDS[pod];
    setSparks((prev) => [...prev, { id, x, y }]);
    const timer = window.setTimeout(() => {
      setSparks((prev) => prev.filter((item) => item.id !== id));
    }, 480);
    sparkTimersRef.current.push(timer);
  };

  useEffect(() => {
    if (!mood.pending) return;
    setAwake({ pod1: true, pod2: true, pod3: true });
    setHops((prev) => ({ pod1: prev.pod1 + 1, pod2: prev.pod2 + 1, pod3: prev.pod3 + 1 }));
    emitSpark("pod1");
    emitSpark("pod2");
    emitSpark("pod3");
  }, [mood.pending]);

  useEffect(() => {
    const el = stageRef.current;
    if (!el) return;
    if (mood.focus === "username") {
      const x = Math.min(-1, -7.5 + mood.usernameLength * 0.35);
      el.style.setProperty("--look-x", `${x.toFixed(1)}px`);
      el.style.setProperty("--look-y", "1px");
      el.style.setProperty("--px", "-3px");
      el.style.setProperty("--py", "0px");
    } else if (mood.focus === "password" || mood.focus === "confirm") {
      el.style.setProperty("--look-x", mood.passwordVisible ? "-5.5px" : "0px");
      el.style.setProperty("--look-y", mood.passwordVisible ? "1px" : "0px");
      el.style.setProperty("--px", mood.passwordVisible ? "-2px" : "0px");
      el.style.setProperty("--py", "0px");
    } else {
      el.style.setProperty("--look-x", "0px");
      el.style.setProperty("--look-y", "0px");
      el.style.setProperty("--px", "0px");
      el.style.setProperty("--py", "0px");
    }
  }, [mood.focus, mood.usernameLength, mood.passwordVisible]);

  useEffect(() => {
    return () => {
      if (pokeTimerRef.current !== null) window.clearTimeout(pokeTimerRef.current);
      for (const timer of sparkTimersRef.current) window.clearTimeout(timer);
    };
  }, []);

  const handlePointerMove = (e: React.PointerEvent<HTMLDivElement>) => {
    if (mood.focus !== "idle") return;
    const el = stageRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const nx = (e.clientX - (rect.left + rect.width / 2)) / (rect.width / 2);
    const ny = (e.clientY - (rect.top + rect.height / 2)) / (rect.height / 2);
    const clamp = (v: number, lim: number) => Math.max(-lim, Math.min(lim, v));
    el.style.setProperty("--look-x", `${clamp(nx * 8, 8).toFixed(1)}px`);
    el.style.setProperty("--look-y", `${clamp(ny * 5.5, 5.5).toFixed(1)}px`);
    el.style.setProperty("--px", `${clamp(nx * 5, 5).toFixed(1)}px`);
    el.style.setProperty("--py", `${clamp(ny * 3.5, 3.5).toFixed(1)}px`);
  };

  const handlePointerLeave = () => {
    if (mood.focus !== "idle") return;
    const el = stageRef.current;
    if (!el) return;
    el.style.setProperty("--look-x", "0px");
    el.style.setProperty("--look-y", "0px");
    el.style.setProperty("--px", "0px");
    el.style.setProperty("--py", "0px");
  };

  const wakePod = (pod: PodId) => {
    setAwake((prev) => ({ ...prev, [pod]: true }));
    setHops((prev) => ({ ...prev, [pod]: prev[pod] + 1 }));
    setPulses((prev) => ({ ...prev, [pod]: prev[pod] + 1 }));
    emitSpark(pod);
  };

  const handleTogglePod = (pod: PodId) => {
    setAwake((prev) => {
      const next = !prev[pod];
      if (next) {
        setHops((h) => ({ ...h, [pod]: h[pod] + 1 }));
        setPulses((p) => ({ ...p, [pod]: p[pod] + 1 }));
        emitSpark(pod);
      }
      return { ...prev, [pod]: next };
    });
  };

  const handleHeroPoke = () => {
    setHeroHop((n) => n + 1);
    setPokeHappy(true);
    if (pokeTimerRef.current !== null) window.clearTimeout(pokeTimerRef.current);
    pokeTimerRef.current = window.setTimeout(() => setPokeHappy(false), 780);
    (["pod1", "pod2", "pod3"] as PodId[]).forEach((pod) => {
      if (!awake[pod]) wakePod(pod);
    });
  };

  return (
    <div
      ref={stageRef}
      onPointerMove={handlePointerMove}
      onPointerLeave={handlePointerLeave}
      className="pd-studio-stage relative flex h-full w-full items-center justify-center overflow-hidden rounded-sheet border border-border bg-surface p-6 select-none"
      style={{
        ["--look-x" as string]: "0px",
        ["--look-y" as string]: "0px",
        ["--px" as string]: "0px",
        ["--py" as string]: "0px",
      }}
    >
      <style>{`
        .pd-studio-stage {
          --hero-top: #faf9f5;
          --hero-mid: #f0eee8;
          --hero-bot: #dcd9d0;
          --hero-stroke: #57554e;
          --hero-sheen: rgba(255, 255, 255, 0.9);
          --arm-sheen: rgba(255, 255, 255, 0.6);
          --hero-detail: #b7b4aa;
          --dock-top: #262623;
          --dock-mid: #1c1c1a;
          --dock-bot: #141412;
          --pod-top: #292926;
          --pod-mid: #1d1d1b;
          --pod-bot: #151513;
          --hw-stroke: #3c3b36;
          --screen-bg: #0f0f0d;
          --screen-bezel: #2e2d29;
          --cable: #2b2b27;
          --cable-sheen: rgba(255, 255, 255, 0.2);
          --sheen: rgba(255, 255, 255, 0.2);
          --shadow-opacity: 0.62;
          --shadow-soft: 0.34;
          --refl-opacity: 0.28;
          --spot-color: #6ee7a0;
        }
        html[data-theme="light"] .pd-studio-stage {
          --hero-top: #2d2d29;
          --hero-mid: #1e1e1b;
          --hero-bot: #121210;
          --hero-stroke: #111110;
          --hero-sheen: rgba(255, 255, 255, 0.22);
          --arm-sheen: rgba(255, 255, 255, 0.16);
          --hero-detail: #52514b;
          --dock-top: #f7f6f2;
          --dock-mid: #eeece6;
          --dock-bot: #e2dfd7;
          --pod-top: #faf9f6;
          --pod-mid: #f0eee8;
          --pod-bot: #e4e1d9;
          --hw-stroke: #c9c6bc;
          --screen-bg: #111110;
          --screen-bezel: #32312d;
          --cable: #242420;
          --cable-sheen: rgba(255, 255, 255, 0.36);
          --sheen: rgba(255, 255, 255, 0.92);
          --shadow-opacity: 0.12;
          --shadow-soft: 0.06;
          --refl-opacity: 0.24;
          --spot-color: #181816;
        }
        .pd-look-layer {
          transform: translate(var(--look-x, 0px), var(--look-y, 0px));
          transition: transform 180ms cubic-bezier(0.22, 1, 0.36, 1);
        }
        .pd-look-layer-sub {
          transform: translate(calc(var(--look-x, 0px) * 0.36), calc(var(--look-y, 0px) * 0.36));
          transition: transform 200ms cubic-bezier(0.22, 1, 0.36, 1);
        }
        .pd-parallax-back {
          transform: translate(calc(var(--px, 0px) * -0.45), calc(var(--py, 0px) * -0.35));
          transition: transform 240ms cubic-bezier(0.22, 1, 0.36, 1);
        }
        .pd-arm {
          transition: transform 340ms cubic-bezier(0.22, 1.15, 0.36, 1);
        }
        @keyframes pd-peace-sway {
          0%, 100% { transform: rotate(-3.5deg); }
          50% { transform: rotate(3.5deg); }
        }
        @keyframes pd-hero-float {
          0%, 100% { transform: translateY(0px); }
          50% { transform: translateY(-3.5px); }
        }
        @keyframes pd-hero-hop {
          0% { transform: translateY(0px) scale(1, 1); }
          25% { transform: translateY(2px) scale(1.03, 0.95); }
          55% { transform: translateY(-16px) scale(0.97, 1.04); }
          80% { transform: translateY(2px) scale(1.02, 0.98); }
          100% { transform: translateY(0px) scale(1, 1); }
        }
        @keyframes pd-hero-shake {
          0%, 100% { transform: translateX(0px) rotate(0deg); }
          20% { transform: translateX(-8px) rotate(-2.5deg); }
          40% { transform: translateX(8px) rotate(2.5deg); }
          60% { transform: translateX(-5px) rotate(-1.5deg); }
          80% { transform: translateX(3px) rotate(1deg); }
        }
        @keyframes pd-idle-blink {
          0%, 92%, 100% { transform: scaleY(1); }
          95% { transform: scaleY(0.12); }
        }
        @keyframes pd-pod-hop {
          0% { transform: translateY(0px) scale(1, 1); }
          30% { transform: translateY(-11px) scale(0.96, 1.05); }
          70% { transform: translateY(2px) scale(1.03, 0.97); }
          100% { transform: translateY(0px) scale(1, 1); }
        }
        @keyframes pd-pod-breathe {
          0%, 100% { transform: scale(1, 1); }
          50% { transform: scale(1.02, 0.98); }
        }
        @keyframes pd-float-z {
          0% { opacity: 0; transform: translate(0px, 4px) scale(0.85); }
          30% { opacity: 0.72; }
          100% { opacity: 0; transform: translate(5px, -16px) scale(1.05); }
        }
        @keyframes pd-cable-flow {
          from { stroke-dashoffset: 34; }
          to { stroke-dashoffset: 0; }
        }
        @keyframes pd-cable-burst {
          0% { stroke-dashoffset: 74; opacity: 1; }
          100% { stroke-dashoffset: 0; opacity: 0; }
        }
        @keyframes pd-spark-pop {
          0% { opacity: 1; transform: scale(0.4); }
          100% { opacity: 0; transform: scale(1.35); }
        }
        @media (prefers-reduced-motion: no-preference) {
          .pd-peace-sway { animation: pd-peace-sway 2.8s ease-in-out infinite; }
          .pd-hero-float { animation: pd-hero-float 4.8s ease-in-out infinite; }
          .pd-hero-hop { transform-box: fill-box; transform-origin: center bottom; animation: pd-hero-hop 540ms cubic-bezier(0.22, 1, 0.36, 1) 1; }
          .pd-hero-shake { transform-box: fill-box; transform-origin: center bottom; animation: pd-hero-shake 420ms ease-in-out 1; }
          .pd-idle-blink { transform-box: fill-box; transform-origin: center; animation: pd-idle-blink 5.4s ease-in-out infinite; }
          .pd-pod-hop { transform-box: fill-box; transform-origin: center bottom; animation: pd-pod-hop 420ms cubic-bezier(0.22, 1, 0.36, 1) 1; }
          .pd-pod-breathe { transform-box: fill-box; transform-origin: center bottom; animation: pd-pod-breathe 3.8s ease-in-out infinite; }
          .pd-float-z-1 { transform-box: fill-box; transform-origin: center; animation: pd-float-z 2.6s ease-out infinite; }
          .pd-float-z-2 { transform-box: fill-box; transform-origin: center; animation: pd-float-z 2.6s ease-out 1.1s infinite; }
          .pd-cable-flow { animation: pd-cable-flow 1.1s linear infinite; }
          .pd-cable-burst { animation: pd-cable-burst 680ms cubic-bezier(0.22, 1, 0.36, 1) forwards; }
          .pd-spark-pop { transform-box: fill-box; transform-origin: left center; animation: pd-spark-pop 460ms ease-out forwards; }
        }
      `}</style>

      <svg viewBox="0 0 640 420" className="h-auto w-full max-w-[660px] overflow-visible">
        <StudioDefs />
        <PodRig
          awake={awake}
          hops={hops}
          pulses={pulses}
          pending={mood.pending}
          sparks={sparks}
          onTogglePod={handleTogglePod}
        />
        <HeroBuddy
          expression={expression}
          hopCount={heroHop}
          errorKey={mood.errorKey}
          onPoke={handleHeroPoke}
        />
      </svg>
    </div>
  );
}
