import { IsometricPortal } from "./portal";
import { IsometricServiceNode } from "./service-node";
import { isoPts, projectIso } from "./geometry";

export function SceneEnd() {
  return (
    <>
          {/* 7. Center 3D Isometric Evaluation Slab + Ground Pedestal (X = 162..218, Y = -32..32, Z = 50..62) */}
          <g>
            {/* Ground shadow */}
            <polygon
              points={isoPts([
                [165, -35, 0],
                [221, -35, 0],
                [221, 29, 0],
                [165, 29, 0],
              ])}
              fill="var(--color-fg)"
              fillOpacity="0.06"
            />

            {/* Support pedestal anchoring slab to Z = 0 */}
            <polygon
              points={isoPts([
                [182, -10, 0],
                [198, -10, 0],
                [198, 10, 0],
                [182, 10, 0],
              ])}
              fill="var(--color-surface-2)"
              className="text-border-strong"
              stroke="currentColor"
              strokeWidth="0.95"
            />
            <polyline
              points={isoPts([
                [190, 0, 0],
                [190, 0, 50],
              ])}
              fill="none"
              className="text-border-strong"
              stroke="currentColor"
              strokeWidth="1.15"
              strokeDasharray="2 2"
            />

            {/* Front-left face */}
            <polygon
              points={isoPts([
                [162, -32, 62],
                [218, -32, 62],
                [218, -32, 50],
                [162, -32, 50],
              ])}
              fill="var(--color-surface-2)"
            />

            {/* Front-right face */}
            <polygon
              points={isoPts([
                [218, -32, 62],
                [218, 32, 62],
                [218, 32, 50],
                [218, -32, 50],
              ])}
              fill="var(--color-surface)"
            />

            {/* Top face */}
            <polygon
              points={isoPts([
                [162, -32, 62],
                [218, -32, 62],
                [218, 32, 62],
                [162, 32, 62],
              ])}
              fill="url(#pd-card-fill)"
            />

            {/* Inner top ridge */}
            <polyline
              points={isoPts([
                [162, -32, 62],
                [218, -32, 62],
                [218, 32, 62],
              ])}
              fill="none"
              className="text-fg-2"
              stroke="currentColor"
              strokeWidth="1"
            />

            {/* Outer silhouette */}
            <polygon
              points={isoPts([
                [162, -32, 62],
                [162, 32, 62],
                [218, 32, 62],
                [218, 32, 50],
                [218, -32, 50],
                [162, -32, 50],
              ])}
              fill="none"
              className="text-fg"
              stroke="currentColor"
              strokeWidth="1.3"
              strokeLinejoin="round"
            />

            {/* Isometric contract schema lines on top face */}
            <polyline
              points={isoPts([
                [176, -18, 62],
                [176, 18, 62],
              ])}
              fill="none"
              className="text-fg"
              stroke="currentColor"
              strokeWidth="1.3"
              strokeLinecap="round"
            />
            <polyline
              points={isoPts([
                [190, -18, 62],
                [190, 10, 62],
              ])}
              fill="none"
              className="text-muted"
              stroke="currentColor"
              strokeWidth="1.15"
              strokeLinecap="round"
            />
            <polyline
              points={isoPts([
                [204, -18, 62],
                [204, 14, 62],
              ])}
              fill="none"
              className="text-muted"
              stroke="currentColor"
              strokeWidth="1.15"
              strokeLinecap="round"
            />
            <circle
              cx={projectIso(204, 21, 62)[0]}
              cy={projectIso(204, 21, 62)[1]}
              r="2.6"
              className="pd-anim-beacon fill-green"
            />
          </g>

          {/* 8. Three Branching Isometric Conduits passing cleanly inside Portal 2 aperture (X = 282, R_in = 49) */}
          <g fill="none">
            {[
              { yTarget: 64, animClass: "pd-anim-stream-1", width: "1.8", tone: "text-fg" },
              { yTarget: 0, animClass: "pd-anim-stream-2", width: "1.8", tone: "text-fg" },
              { yTarget: -64, animClass: "pd-anim-stream-3", width: "1.6", tone: "text-fg-2" },
            ].map(({ yTarget, animClass, width, tone }) => {
              const pts = isoPts([
                [218, yTarget * 0.18, 56],
                [282, yTarget * 0.4, 52],
                [318, yTarget, 14],
                [334, yTarget, 14],
              ]);
              return (
                <g key={yTarget}>
                  <polyline
                    points={pts}
                    className="text-border-strong"
                    stroke="currentColor"
                    strokeWidth="1.1"
                    strokeDasharray="2 4"
                    strokeLinejoin="round"
                  />
                  <polyline
                    points={pts}
                    className={`${animClass} ${tone}`}
                    stroke="currentColor"
                    strokeWidth={width}
                    strokeDasharray="12 32"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                  />
                </g>
              );
            })}
          </g>

          {/* 9. Portal 2 (Runtime Isolation Ring, X = 282) — Front Half */}
          <IsometricPortal x={282} cy={0} cz={56} outerR={56} innerR={49} depth={6} dashed layer="front" />

          {/* 10. Downstream 3D Isometric Service Stack (ordered back-to-front by depth) */}
          <g>
            {/* Internal lateral mesh bus connecting the 3 services along Y */}
            <polyline
              points={isoPts([
                [366, 64, 14],
                [366, -64, 14],
              ])}
              fill="none"
              className="text-border-strong"
              stroke="currentColor"
              strokeWidth="1.15"
              strokeDasharray="2 2"
            />

            <IsometricServiceNode x={366} y={64} port=":8080" primary />
            <IsometricServiceNode x={366} y={0} port=":8081" />
            <IsometricServiceNode x={366} y={-64} port=":8082" />
          </g>

          {/* 11. Directional Chevrons centered on the Y = 0 centerline on the Z = 0 isometric plane */}
          <g className="text-fg-2">
            {[
              { x0: 420, animClass: "pd-anim-chevron-1" },
              { x0: 444, animClass: "pd-anim-chevron-2" },
              { x0: 468, animClass: "pd-anim-chevron-3" },
            ].map(({ x0, animClass }) => (
              <polygon
                key={x0}
                points={isoPts([
                  [x0, -4, 0],
                  [x0 + 10, -4, 0],
                  [x0 + 10, -8.5, 0],
                  [x0 + 18, 0, 0],
                  [x0 + 10, 8.5, 0],
                  [x0 + 10, 4, 0],
                  [x0, 4, 0],
                ])}
                fill="none"
                stroke="currentColor"
                strokeWidth="1.15"
                strokeLinejoin="round"
                className={animClass}
              />
            ))}
          </g>
    </>
  );
}
