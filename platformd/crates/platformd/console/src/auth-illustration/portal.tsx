import { arcPath, extrudedBandPath, isoPts } from "./geometry";

/**
 * True 3D isometric ring lying in the YZ plane, tangent to the Z=0 floor at (x, cy, 0).
 * Split along the true isometric depth horizon (theta = 45 deg and 225 deg).
 */
export function IsometricPortal({
  x,
  cy = 0,
  cz = 56,
  outerR = 56,
  innerR = 49,
  depth = 6,
  dashed = false,
  layer,
}: {
  x: number;
  cy?: number;
  cz?: number;
  outerR?: number;
  innerR?: number;
  depth?: number;
  dashed?: boolean;
  layer: "back" | "front";
}) {
  const xBack = x - depth / 2;
  const xFront = x + depth / 2;

  // Front half (closer to camera): 45 deg -> 225 deg
  // Back half (farther from camera): 225 deg -> 405 deg
  const startDeg = layer === "front" ? 45 : 225;
  const endDeg = layer === "front" ? 225 : 405;

  const dashProps = dashed ? { strokeDasharray: "4.5 4.5", className: "pd-anim-ring" } : {};

  return (
    <g>
      {layer === "back" ? (
        <>
          {/* Ground contact shadow along the Y axis on Z = 0 */}
          <polygon
            points={isoPts([
              [x - 5, cy - 48, 0],
              [x + 6, cy - 48, 0],
              [x + 6, cy + 48, 0],
              [x - 5, cy + 48, 0],
            ])}
            fill="var(--color-fg)"
            fillOpacity="0.06"
          />

          {/* Isometric floor mounting saddle at (x, cy, 0) */}
          <polygon
            points={isoPts([
              [x - 7, cy - 16, 0],
              [x + 7, cy - 16, 0],
              [x + 7, cy + 16, 0],
              [x - 7, cy + 16, 0],
            ])}
            fill="var(--color-surface-2)"
            className="text-border-strong"
            stroke="currentColor"
            strokeWidth="1"
          />

          {/* YZ coordinate crosshairs inside the ring plane */}
          <polyline
            points={isoPts([
              [x, cy - innerR + 4, cz],
              [x, cy + innerR - 4, cz],
            ])}
            fill="none"
            className="text-border-strong"
            stroke="currentColor"
            strokeWidth="0.75"
            strokeDasharray="2 3"
          />
          <polyline
            points={isoPts([
              [x, cy, cz - innerR + 4],
              [x, cy, cz + innerR - 4],
            ])}
            fill="none"
            className="text-border-strong"
            stroke="currentColor"
            strokeWidth="0.75"
            strokeDasharray="2 3"
          />
        </>
      ) : null}

      {/* 3D extruded ring wall thickness */}
      <path
        d={extrudedBandPath(xBack, xFront, cy, cz, outerR, startDeg, endDeg)}
        fill="var(--color-surface-2)"
        fillOpacity={layer === "front" ? "0.7" : "0.45"}
      />

      {/* Back rim edge */}
      <path
        d={arcPath(xBack, cy, cz, outerR, startDeg, endDeg)}
        fill="none"
        className={layer === "front" ? "text-fg-2" : "text-border-strong"}
        stroke="currentColor"
        strokeWidth="0.95"
        {...dashProps}
      />

      {/* Front outer rim */}
      <path
        d={arcPath(xFront, cy, cz, outerR, startDeg, endDeg)}
        fill="none"
        className={layer === "front" ? "text-fg" : "text-fg-2"}
        stroke="currentColor"
        strokeWidth={layer === "front" ? "1.35" : "1.15"}
        {...dashProps}
      />

      {/* Front inner aperture rim */}
      <path
        d={arcPath(xFront, cy, cz, innerR, startDeg, endDeg)}
        fill="none"
        className={layer === "front" ? "text-fg-2" : "text-border-strong"}
        stroke="currentColor"
        strokeWidth="0.95"
        {...dashProps}
      />

      {/* Cardinal tick marks on the YZ ring face */}
      {(layer === "front" ? [90, 180] : [0, 270]).map((deg) => {
        const rad = (deg * Math.PI) / 180;
        const cos = Math.cos(rad);
        const sin = Math.sin(rad);
        return (
          <polyline
            key={deg}
            points={isoPts([
              [xFront, cy + (innerR - 4) * cos, cz + (innerR - 4) * sin],
              [xFront, cy + (outerR + 3) * cos, cz + (outerR + 3) * sin],
            ])}
            fill="none"
            className="text-fg-2"
            stroke="currentColor"
            strokeWidth="1"
          />
        );
      })}
    </g>
  );
}

