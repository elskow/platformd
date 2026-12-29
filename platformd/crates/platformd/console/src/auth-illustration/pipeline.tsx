import { projectIso } from "./geometry";
import { SceneEnd } from "./scene-end";
import { SceneStart } from "./scene-start";

export function RuntimePipelineIllustration({ active }: { active: boolean }) {
  const [flakeTagX, flakeTagY] = projectIso(12, 0, 102);

  return (
    <div className="relative flex h-full w-full items-center justify-center overflow-hidden rounded-card border border-border bg-surface-2/65 p-6">
      <style>{`
        @keyframes pd-ring-orbit {
          to { stroke-dashoffset: -36; }
        }
        @keyframes pd-stream-flow {
          to { stroke-dashoffset: -44; }
        }
        @keyframes pd-float-flake {
          0%, 100% { transform: translateY(0px); }
          50% { transform: translateY(-4px); }
        }
        @keyframes pd-chevron-pulse {
          0%, 100% { opacity: 0.25; }
          50% { opacity: 0.95; }
        }
        @keyframes pd-beacon {
          0%, 100% { opacity: 0.45; transform: scale(1); }
          50% { opacity: 1; transform: scale(1.25); }
        }
        @media (prefers-reduced-motion: no-preference) {
          .pd-anim-ring {
            animation: pd-ring-orbit 4.5s linear infinite;
          }
          .pd-anim-stream-1 {
            animation: pd-stream-flow var(--stream-speed, 1.9s) linear infinite;
          }
          .pd-anim-stream-2 {
            animation: pd-stream-flow var(--stream-speed, 1.9s) linear -0.6s infinite;
          }
          .pd-anim-stream-3 {
            animation: pd-stream-flow var(--stream-speed, 1.9s) linear -1.2s infinite;
          }
          .pd-anim-float-flake {
            animation: pd-float-flake 5.4s ease-in-out infinite;
          }
          .pd-anim-chevron-1 {
            animation: pd-chevron-pulse 2.2s ease-in-out 0s infinite;
          }
          .pd-anim-chevron-2 {
            animation: pd-chevron-pulse 2.2s ease-in-out 0.28s infinite;
          }
          .pd-anim-chevron-3 {
            animation: pd-chevron-pulse 2.2s ease-in-out 0.56s infinite;
          }
          .pd-anim-beacon {
            transform-box: fill-box;
            transform-origin: center;
            animation: pd-beacon 2.4s ease-in-out infinite;
          }
        }
      `}</style>

      {/* Soft radial ambient glow */}
      <div
        aria-hidden="true"
        className="pointer-events-none absolute inset-0"
        style={{
          background:
            "radial-gradient(circle at 50% 48%, color-mix(in srgb, var(--color-surface) 75%, transparent) 0%, transparent 68%)",
        }}
      />

      {/* Center Animated Line-Art SVG */}
      <div className="relative z-10 flex w-full items-center justify-center">
        <svg
          viewBox="0 0 680 495"
          className="h-auto w-full max-w-[650px] select-none overflow-visible"
          aria-hidden="true"
          style={{ ["--stream-speed" as string]: active ? "0.6s" : "1.9s" }}
        >
          <defs>
            <linearGradient id="pd-card-fill" x1="0%" y1="0%" x2="0%" y2="100%">
              <stop offset="0%" stopColor="var(--color-surface)" stopOpacity="0.99" />
              <stop offset="100%" stopColor="var(--color-surface-2)" stopOpacity="0.94" />
            </linearGradient>

            <linearGradient id="pd-cube-top" x1="0%" y1="0%" x2="100%" y2="100%">
              <stop offset="0%" stopColor="var(--color-surface)" stopOpacity="1" />
              <stop offset="100%" stopColor="var(--color-surface-2)" stopOpacity="0.96" />
            </linearGradient>

            <pattern id="pd-iso-hatch" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(30)">
              <line
                x1="0"
                y1="0"
                x2="0"
                y2="6"
                stroke="var(--color-border-strong)"
                strokeWidth="1"
                strokeOpacity="0.55"
              />
            </pattern>
          </defs>

          <SceneStart flakeTagX={flakeTagX} flakeTagY={flakeTagY} />
          <SceneEnd />
        </svg>
      </div>
    </div>
  );
}
