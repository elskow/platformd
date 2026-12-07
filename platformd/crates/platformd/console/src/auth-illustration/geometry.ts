export const ISO_COS = 0.8660254;
export const ISO_SIN = 0.5;
const ORIGIN_X = 148;
const ORIGIN_Y = 182;

export function projectIso(x: number, y: number, z = 0): [number, number] {
  return [Number((ORIGIN_X + ISO_COS * (x + y)).toFixed(2)), Number((ORIGIN_Y + ISO_SIN * (x - y) - z).toFixed(2))];
}

export function isoPts(points: ReadonlyArray<readonly [number, number, number]>): string {
  return points.map(([x, y, z]) => projectIso(x, y, z).join(",")).join(" ");
}

export function arcPath(x: number, cy: number, cz: number, r: number, startDeg: number, endDeg: number, steps = 40): string {
  const cmds: string[] = [];
  for (let i = 0; i <= steps; i++) {
    const deg = startDeg + ((endDeg - startDeg) * i) / steps;
    const rad = (deg * Math.PI) / 180;
    const [px, py] = projectIso(x, cy + r * Math.cos(rad), cz + r * Math.sin(rad));
    cmds.push(`${i === 0 ? "M" : "L"} ${px} ${py}`);
  }
  return cmds.join(" ");
}

export function extrudedBandPath(
  xBack: number,
  xFront: number,
  cy: number,
  cz: number,
  r: number,
  startDeg: number,
  endDeg: number,
  steps = 40,
): string {
  const frontPts: string[] = [];
  const backPts: string[] = [];
  for (let i = 0; i <= steps; i++) {
    const deg = startDeg + ((endDeg - startDeg) * i) / steps;
    const rad = (deg * Math.PI) / 180;
    const y = cy + r * Math.cos(rad);
    const z = cz + r * Math.sin(rad);
    frontPts.push(projectIso(xFront, y, z).join(" "));
    backPts.unshift(projectIso(xBack, y, z).join(" "));
  }
  return `M ${frontPts.join(" L ")} L ${backPts.join(" L ")} Z`;
}
