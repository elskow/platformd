import type { PodId } from "./types";

export const CABLES: Record<PodId, string> = {
  pod1: "M 182 308 C 164 328, 152 328, 136 308",
  pod2: "M 458 298 C 478 298, 480 264, 502 260",
  pod3: "M 458 316 C 468 334, 474 334, 482 320",
};

export function BraidedCable({
  id,
  d,
  pulse,
  pending,
}: {
  id: PodId;
  d: string;
  pulse: number;
  pending: boolean;
}) {
  return (
    <g fill="none" strokeLinecap="round">
      <path d={d} transform="translate(0, 4)" stroke="#000000" strokeOpacity="var(--shadow-soft)" strokeWidth="7" />
      <path d={d} stroke="var(--cable)" strokeWidth="5.2" />
      <path d={d} transform="translate(0, -1.2)" stroke="var(--cable-sheen)" strokeWidth="1.25" />
      {pending ? (
        <path
          d={d}
          stroke="#6ee7a0"
          strokeWidth="2.8"
          strokeDasharray="12 22"
          filter="url(#pd-mint-glow)"
          className="pd-cable-flow"
        />
      ) : null}
      {pulse > 0 && !pending ? (
        <path
          key={`${id}-p-${pulse}`}
          d={d}
          stroke="#6ee7a0"
          strokeWidth="3.2"
          strokeDasharray="18 56"
          filter="url(#pd-mint-glow)"
          className="pd-cable-burst"
        />
      ) : null}
    </g>
  );
}
