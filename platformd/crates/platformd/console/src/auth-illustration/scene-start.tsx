import { IsometricPortal } from "./portal";
import { isoPts, projectIso } from "./geometry";

export function SceneStart({ flakeTagX, flakeTagY }: { flakeTagX: number; flakeTagY: number }) {
  return (
    <>
          {/* 1. Unified Isometric Ground Plane (Z = 0, centered on Y = 0) */}
          <g>
            <polygon
              points={isoPts([
                [-44, -104, 0],
                [502, -104, 0],
                [502, 104, 0],
                [-44, 104, 0],
              ])}
              fill="var(--color-surface)"
              fillOpacity="0.35"
              className="text-border-strong"
              stroke="currentColor"
              strokeWidth="1"
            />

            {/* Isometric grid lines along +Y (constant X, 78-unit spacing) */}
            {[-44, 34, 112, 190, 268, 346, 424, 502].map((gx) => (
              <polyline
                key={`gx-${gx}`}
                points={isoPts([
                  [gx, -104, 0],
                  [gx, 104, 0],
                ])}
                fill="none"
                className="text-border-strong"
                stroke="currentColor"
                strokeWidth="0.75"
                strokeOpacity="0.45"
              />
            ))}

            {/* Isometric grid lines along +X (constant Y, Y = 0 is the exact centerline) */}
            {[-104, -52, 0, 52, 104].map((gy) => (
              <polyline
                key={`gy-${gy}`}
                points={isoPts([
                  [-44, gy, 0],
                  [502, gy, 0],
                ])}
                fill="none"
                className="text-border-strong"
                stroke="currentColor"
                strokeWidth="0.75"
                strokeOpacity={gy === 0 ? "0.7" : "0.45"}
                strokeDasharray={gy === 0 ? "3 3" : undefined}
              />
            ))}
          </g>

          {/* 2. Portal 1 (Evaluation Gate, X = 96, tangent to floor at Z = 0) — Back Half */}
          <IsometricPortal x={96} cy={0} cz={56} outerR={56} innerR={49} depth={6} layer="back" />

          {/* 3. Flake Shadow & 3D Isometric Flake Artifact (X = 12, Y = 0, Z = 28..80) */}
          <polygon
            points={isoPts([
              [-14, -26, 0],
              [38, -26, 0],
              [38, 26, 0],
              [-14, 26, 0],
            ])}
            fill="var(--color-fg)"
            fillOpacity="0.08"
          />

          <g className="pd-anim-float-flake">
            {/* Leader line & label pill */}
            <line
              x1={flakeTagX}
              y1={flakeTagY - 12}
              x2={flakeTagX}
              y2={flakeTagY + 14}
              className="text-border-strong"
              stroke="currentColor"
              strokeWidth="1"
              strokeDasharray="2 2"
            />
            <rect
              x={flakeTagX - 39}
              y={flakeTagY - 34}
              width="78"
              height="22"
              rx="6"
              fill="var(--color-surface)"
              className="text-border-strong"
              stroke="currentColor"
              strokeWidth="1"
            />
            <text x={flakeTagX} y={flakeTagY - 19.5} textAnchor="middle" className="fill-fg-2 font-mono text-[10px]">
              flake.nix
            </text>

            {/* Top face (Z = 80) */}
            <polygon
              points={isoPts([
                [-14, -26, 80],
                [38, -26, 80],
                [38, 26, 80],
                [-14, 26, 80],
              ])}
              fill="url(#pd-cube-top)"
            />

            {/* Front-left face (Y = -26) */}
            <polygon
              points={isoPts([
                [-14, -26, 80],
                [38, -26, 80],
                [38, -26, 28],
                [-14, -26, 28],
              ])}
              fill="var(--color-surface-2)"
            />
            <polygon
              points={isoPts([
                [-14, -26, 80],
                [38, -26, 80],
                [38, -26, 28],
                [-14, -26, 28],
              ])}
              fill="url(#pd-iso-hatch)"
            />

            {/* Front-right face (X = 38) */}
            <polygon
              points={isoPts([
                [38, -26, 80],
                [38, 26, 80],
                [38, 26, 28],
                [38, -26, 28],
              ])}
              fill="var(--color-surface)"
            />

            {/* Inner ridges */}
            <polyline
              points={isoPts([
                [-14, -26, 80],
                [38, -26, 80],
                [38, 26, 80],
              ])}
              fill="none"
              className="text-fg-2"
              stroke="currentColor"
              strokeWidth="1.15"
              strokeLinejoin="round"
            />
            <polyline
              points={isoPts([
                [38, -26, 80],
                [38, -26, 28],
              ])}
              fill="none"
              className="text-fg-2"
              stroke="currentColor"
              strokeWidth="1.15"
            />

            {/* Outer isometric cube silhouette */}
            <polygon
              points={isoPts([
                [-14, -26, 80],
                [-14, 26, 80],
                [38, 26, 80],
                [38, 26, 28],
                [38, -26, 28],
                [-14, -26, 28],
              ])}
              fill="none"
              className="text-fg"
              stroke="currentColor"
              strokeWidth="1.35"
              strokeLinejoin="round"
            />

            {/* Top-face Nix-inspired geometric lattice */}
            <g className="text-fg-2" stroke="currentColor" strokeWidth="1">
              <polyline
                points={isoPts([
                  [-4, 0, 80],
                  [28, 0, 80],
                ])}
                fill="none"
              />
              <polyline
                points={isoPts([
                  [12, -16, 80],
                  [12, 16, 80],
                ])}
                fill="none"
              />
              <polyline
                points={isoPts([
                  [0, -12, 80],
                  [24, 12, 80],
                ])}
                fill="none"
                strokeDasharray="2 2"
              />
              <polyline
                points={isoPts([
                  [24, -12, 80],
                  [0, 12, 80],
                ])}
                fill="none"
                strokeDasharray="2 2"
              />
            </g>
            <circle cx={projectIso(12, 0, 80)[0]} cy={projectIso(12, 0, 80)[1]} r="3" className="fill-fg" />

            {/* Output socket on front-right face at Z = 56 (aligned with Portal 1 center) */}
            <circle
              cx={projectIso(38, 0, 56)[0]}
              cy={projectIso(38, 0, 56)[1]}
              r="3.2"
              fill="var(--color-surface)"
              className="text-fg"
              stroke="currentColor"
              strokeWidth="1.3"
            />
          </g>

          {/* 4. Input Conduit along +X passing straight through Portal 1 center (X = 38 -> 162, Y = 0, Z = 56) */}
          <g fill="none">
            <polyline
              points={isoPts([
                [38, 0, 56],
                [162, 0, 56],
              ])}
              className="text-border-strong"
              stroke="currentColor"
              strokeWidth="1.15"
              strokeDasharray="2 4"
            />
            <polyline
              points={isoPts([
                [38, 0, 56],
                [162, 0, 56],
              ])}
              className="pd-anim-stream-1 text-fg"
              stroke="currentColor"
              strokeWidth="1.85"
              strokeDasharray="12 32"
              strokeLinecap="round"
            />
          </g>

          {/* 5. Portal 1 (Evaluation Gate, X = 96) — Front Half (occludes incoming conduit) */}
          <IsometricPortal x={96} cy={0} cz={56} outerR={56} innerR={49} depth={6} layer="front" />

          {/* 6. Portal 2 (Runtime Isolation Ring, X = 282, tangent to floor at Z = 0) — Back Half */}
          <IsometricPortal x={282} cy={0} cz={56} outerR={56} innerR={49} depth={6} dashed layer="back" />

    </>
  );
}
