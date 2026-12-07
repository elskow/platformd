import { ISO_COS, ISO_SIN, isoPts, projectIso } from "./geometry";

export function IsometricServiceNode({
  x,
  y,
  port,
  primary = false,
}: {
  x: number;
  y: number;
  port: string;
  primary?: boolean;
}) {
  const halfX = 32;
  const halfY = 22;
  const zBottom = 6;
  const zTop = 22;

  const x0 = x - halfX;
  const x1 = x + halfX;
  const y0 = y - halfY;
  const y1 = y + halfY;

  const [labelX, labelY] = projectIso(x + 8, y + 6, zTop);
  const [ledX, ledY] = projectIso(x - 16, y + 8, zTop);

  return (
    <g>
      {/* Projected shadow on Z=0 ground plane */}
      <polygon
        points={isoPts([
          [x0 + 3, y0 - 3, 0],
          [x1 + 3, y0 - 3, 0],
          [x1 + 3, y1 - 3, 0],
          [x0 + 3, y1 - 3, 0],
        ])}
        fill="var(--color-fg)"
        fillOpacity="0.07"
      />

      {/* Front-left face (Y = y0) */}
      <polygon
        points={isoPts([
          [x0, y0, zTop],
          [x1, y0, zTop],
          [x1, y0, zBottom],
          [x0, y0, zBottom],
        ])}
        fill="var(--color-surface-2)"
      />
      <polygon
        points={isoPts([
          [x0, y0, zTop],
          [x1, y0, zTop],
          [x1, y0, zBottom],
          [x0, y0, zBottom],
        ])}
        fill="url(#pd-iso-hatch)"
      />

      {/* Front-right face (X = x1) */}
      <polygon
        points={isoPts([
          [x1, y0, zTop],
          [x1, y1, zTop],
          [x1, y1, zBottom],
          [x1, y0, zBottom],
        ])}
        fill="var(--color-surface)"
      />

      {/* Top face (Z = zTop) */}
      <polygon
        points={isoPts([
          [x0, y0, zTop],
          [x1, y0, zTop],
          [x1, y1, zTop],
          [x0, y1, zTop],
        ])}
        fill="url(#pd-card-fill)"
      />

      {/* Inner ridges */}
      <polyline
        points={isoPts([
          [x0, y0, zTop],
          [x1, y0, zTop],
          [x1, y1, zTop],
        ])}
        fill="none"
        className="text-fg-2"
        stroke="currentColor"
        strokeWidth="1"
      />
      <polyline
        points={isoPts([
          [x1, y0, zTop],
          [x1, y0, zBottom],
        ])}
        fill="none"
        className="text-fg-2"
        stroke="currentColor"
        strokeWidth="1"
      />

      {/* Outer isometric silhouette */}
      <polygon
        points={isoPts([
          [x0, y0, zTop],
          [x0, y1, zTop],
          [x1, y1, zTop],
          [x1, y1, zBottom],
          [x1, y0, zBottom],
          [x0, y0, zBottom],
        ])}
        fill="none"
        className={primary ? "text-fg" : "text-fg-2"}
        stroke="currentColor"
        strokeWidth={primary ? "1.3" : "1.15"}
        strokeLinejoin="round"
      />

      {/* Isometric service lines on top face */}
      <polyline
        points={isoPts([
          [x - 18, y - 4, zTop],
          [x + 14, y - 4, zTop],
        ])}
        fill="none"
        className="text-fg"
        stroke="currentColor"
        strokeWidth="1.25"
        strokeLinecap="round"
      />
      <polyline
        points={isoPts([
          [x - 18, y - 12, zTop],
          [x + 4, y - 12, zTop],
        ])}
        fill="none"
        className="text-muted"
        stroke="currentColor"
        strokeWidth="1.05"
        strokeLinecap="round"
      />

      {/* Status LED */}
      <circle cx={ledX} cy={ledY} r="2.6" className={primary ? "pd-anim-beacon fill-green" : "fill-green"} />

      {/* Port label aligned to the top isometric plane */}
      <text
        transform={`matrix(${ISO_COS}, ${ISO_SIN}, ${ISO_COS}, ${-ISO_SIN}, ${labelX}, ${labelY})`}
        textAnchor="middle"
        className={primary ? "fill-fg font-mono text-[8.5px]" : "fill-fg-2 font-mono text-[8.5px]"}
      >
        {port}
      </text>
    </g>
  );
}

