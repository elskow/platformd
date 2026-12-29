import { BraidedCable, CABLES } from "./braided-cable";
import type { PodId, SparkBurst } from "./types";

interface PodRigProps {
  awake: Record<PodId, boolean>;
  hops: Record<PodId, number>;
  pulses: Record<PodId, number>;
  pending: boolean;
  sparks: SparkBurst[];
  onTogglePod: (id: PodId) => void;
}

function MiniPod({
  id,
  x,
  y,
  w,
  h,
  tilt,
  awake,
  hop,
  standHeight = 8,
  antenna = false,
  zSide = "top",
  onToggle,
}: {
  id: PodId;
  x: number;
  y: number;
  w: number;
  h: number;
  tilt: number;
  awake: boolean;
  hop: number;
  standHeight?: number;
  antenna?: boolean;
  zSide?: "top" | "right";
  onToggle: () => void;
}) {
  const hw = w / 2;
  const hh = h / 2;
  const screenW = w * 0.72;
  const screenH = h * 0.56;
  const eyeX = w * 0.145;
  const eyeR = w * 0.056;
  const legY = hh - 4;
  const shadowY = hh + standHeight + 1;

  return (
    <g transform={`translate(${x}, ${y}) rotate(${tilt})`}>
      {/* Grounded contact shadow */}
      <ellipse cx="0" cy={shadowY} rx={hw * 0.92} ry="5.5" fill="#000000" opacity="var(--shadow-opacity)" />

      {/* Floating zZ glyphs when asleep */}
      {!awake ? (
        <g aria-hidden="true" className="pointer-events-none select-none font-mono font-semibold text-faint">
          <text
            x={zSide === "right" ? hw + 5 : hw * 0.48}
            y={zSide === "right" ? -4 : -hh - 4}
            fontSize="10.5"
            fill="currentColor"
            className="pd-float-z-1"
          >
            z
          </text>
          <text
            x={zSide === "right" ? hw + 13 : hw * 0.72}
            y={zSide === "right" ? -16 : -hh - 17}
            fontSize="12.5"
            fill="currentColor"
            className="pd-float-z-2"
          >
            Z
          </text>
        </g>
      ) : null}

      <g
        role="button"
        tabIndex={0}
        aria-label={`Pod ${id}`}
        aria-pressed={awake}
        onClick={onToggle}
        onKeyDown={(e) => {
          if (e.key === "Enter" || e.key === " ") {
            e.preventDefault();
            onToggle();
          }
        }}
        className="cursor-pointer outline-none"
      >
        <rect x={-hw - 8} y={-hh - 22} width={w + 16} height={h + standHeight + 28} fill="transparent" />

        <g
          key={`${id}-${hop}-${awake ? "on" : "off"}`}
          className={hop > 0 && awake ? "pd-pod-hop" : !awake ? "pd-pod-breathe" : ""}
        >
          {/* Optional beacon antenna on tall mid-back pod */}
          {antenna ? (
            <g>
              <line
                x1="0"
                y1={-hh}
                x2="0"
                y2={-hh - 14}
                stroke="var(--hw-stroke)"
                strokeWidth="3"
                strokeLinecap="round"
              />
              <circle
                cx="0"
                cy={-hh - 16}
                r="4.5"
                fill={awake ? "#6ee7a0" : "var(--hero-detail)"}
                filter={awake ? "url(#pd-led-glow)" : undefined}
              />
            </g>
          ) : null}

          {/* Sculpted short rounded bootie feet (harmonious across all pods) */}
          <rect
            x={-hw * 0.66}
            y={legY}
            width="13"
            height={standHeight + 4}
            rx="6"
            fill="url(#pd-pod-shell)"
            stroke="var(--hw-stroke)"
            strokeWidth="1.35"
          />
          <rect
            x={hw * 0.66 - 13}
            y={legY}
            width="13"
            height={standHeight + 4}
            rx="6"
            fill="url(#pd-pod-shell)"
            stroke="var(--hw-stroke)"
            strokeWidth="1.35"
          />

          {/* Rounded brushed companion chassis */}
          <rect
            x={-hw}
            y={-hh}
            width={w}
            height={h}
            rx="18"
            fill="url(#pd-pod-shell)"
            stroke="var(--hw-stroke)"
            strokeWidth="1.5"
          />
          {/* Top chamfer highlight */}
          <line
            x1={-hw + 16}
            y1={-hh + 4}
            x2={hw - 16}
            y2={-hh + 4}
            stroke="var(--sheen)"
            strokeWidth="2"
            strokeLinecap="round"
          />

          {/* Corner status LED */}
          <circle
            cx={hw - 13}
            cy={-hh + 9}
            r="2.8"
            fill={awake ? "#6ee7a0" : "var(--hero-detail)"}
            filter={awake ? "url(#pd-led-glow)" : undefined}
          />

          {/* Recessed smoked-glass mini OLED */}
          <rect
            x={-screenW / 2}
            y={-screenH / 2 + 2}
            width={screenW}
            height={screenH}
            rx="10"
            fill="var(--screen-bg)"
            stroke="var(--screen-bezel)"
            strokeWidth="1.5"
          />

          {awake ? (
            <g className="pd-look-layer-sub">
              <g filter="url(#pd-led-glow)">
                <circle cx={-eyeX} cy="0.5" r={eyeR} fill="#6ee7a0" />
                <circle cx={-eyeX + eyeR * 0.34} cy={0.5 - eyeR * 0.34} r={eyeR * 0.34} fill="#ffffff" />
                <circle cx={eyeX} cy="0.5" r={eyeR} fill="#6ee7a0" />
                <circle cx={eyeX + eyeR * 0.34} cy={0.5 - eyeR * 0.34} r={eyeR * 0.34} fill="#ffffff" />
              </g>
              <path
                d={`M ${-w * 0.065} ${h * 0.16} C ${-w * 0.02} ${h * 0.22} ${w * 0.02} ${h * 0.22} ${w * 0.065} ${h * 0.16}`}
                stroke="#f4f3ef"
                strokeWidth="2.1"
                strokeLinecap="round"
                fill="none"
              />
            </g>
          ) : (
            <g>
              <path
                d={`M ${-eyeX - 4.5} 1.5 C ${-eyeX - 2} 5 ${-eyeX + 2} 5 ${-eyeX + 4.5} 1.5`}
                stroke="#7f7d75"
                strokeWidth="2.3"
                strokeLinecap="round"
                fill="none"
              />
              <path
                d={`M ${eyeX - 4.5} 1.5 C ${eyeX - 2} 5 ${eyeX + 2} 5 ${eyeX + 4.5} 1.5`}
                stroke="#7f7d75"
                strokeWidth="2.3"
                strokeLinecap="round"
                fill="none"
              />
              <circle cx="0" cy={h * 0.16} r="1.5" fill="#7f7d75" />
            </g>
          )}

          {/* Soft mini-screen glass reflection */}
          <rect
            x={-screenW / 2}
            y={-screenH / 2 + 2}
            width={screenW}
            height={screenH}
            rx="10"
            fill="url(#pd-glass-sheen)"
            className="pointer-events-none"
          />
        </g>
      </g>
    </g>
  );
}

export function PodRig({ awake, hops, pulses, pending, sparks, onTogglePod }: PodRigProps) {
  return (
    <g>
      {/* Subtle studio floor spotlight under the rig */}
      <ellipse cx="320" cy="340" rx="265" ry="44" fill="url(#pd-floor-glow)" />

      {/* Studio floor reflections (soft gradient silhouettes, zero harsh outlines) */}
      <g mask="url(#pd-refl-mask)" opacity="var(--refl-opacity)" aria-hidden="true">
        <rect x="182" y="338" width="276" height="44" rx="14" fill="url(#pd-dock-metal)" />
        <rect x="58" y="338" width="76" height="42" rx="16" fill="url(#pd-pod-shell)" />
        <rect x="502" y="336" width="80" height="32" rx="10" fill="url(#pd-dock-metal)" />
        <rect x="483" y="346" width="62" height="34" rx="14" fill="url(#pd-pod-shell)" />
        {(awake.pod1 || awake.pod2 || awake.pod3 || pending) && (
          <ellipse cx="320" cy="346" rx="110" ry="12" fill="#6ee7a0" opacity="0.18" />
        )}
      </g>

      {/* Draped braided patch cables */}
      <BraidedCable id="pod1" d={CABLES.pod1} pulse={pulses.pod1} pending={pending} />
      <BraidedCable id="pod2" d={CABLES.pod2} pulse={pulses.pod2} pending={pending} />
      <BraidedCable id="pod3" d={CABLES.pod3} pulse={pulses.pod3} pending={pending} />

      {/* Grounded contact shadow beneath Base Patch Dock */}
      <ellipse cx="320" cy="336" rx="146" ry="10" fill="#000000" opacity="var(--shadow-opacity)" />

      {/* Sculpted Base Patch Dock */}
      <g>
        {/* Rubber dock feet */}
        <rect x="204" y="326" width="24" height="8" rx="4" fill="var(--cable)" />
        <rect x="412" y="326" width="24" height="8" rx="4" fill="var(--cable)" />

        {/* Left & right cable jack collars */}
        <rect x="174" y="301" width="12" height="14" rx="4" fill="url(#pd-dock-metal)" stroke="var(--hw-stroke)" strokeWidth="1.4" />
        <rect x="454" y="291" width="12" height="14" rx="4" fill="url(#pd-dock-metal)" stroke="var(--hw-stroke)" strokeWidth="1.4" />
        <rect x="454" y="309" width="12" height="14" rx="4" fill="url(#pd-dock-metal)" stroke="var(--hw-stroke)" strokeWidth="1.4" />

        {/* Main dock body */}
        <rect
          x="182"
          y="284"
          width="276"
          height="46"
          rx="14"
          fill="url(#pd-dock-metal)"
          stroke="var(--hw-stroke)"
          strokeWidth="1.6"
        />
        {/* Upper brushed bevel highlight */}
        <line x1="198" y1="289" x2="442" y2="289" stroke="var(--sheen)" strokeWidth="2.2" strokeLinecap="round" />

        {/* Recessed front indicator bay mirroring the 3 pods' live states */}
        <rect
          x="252"
          y="301"
          width="136"
          height="16"
          rx="8"
          fill="var(--screen-bg)"
          stroke="var(--screen-bezel)"
          strokeWidth="1.2"
        />
        {[
          { cx: 274, on: awake.pod1 || pending },
          { cx: 320, on: awake.pod2 || pending },
          { cx: 366, on: awake.pod3 || pending },
        ].map((led) => (
          <g key={led.cx}>
            <circle
              cx={led.cx}
              cy="309"
              r="3.2"
              fill={led.on ? "#6ee7a0" : "#4b4a45"}
              filter={led.on ? "url(#pd-led-glow)" : undefined}
            />
            <rect x={led.cx + 7} y="307.6" width="16" height="2.8" rx="1.4" fill="#3a3934" />
          </g>
        ))}
      </g>

      {/* Sleek mini desk riser pedestal under Pod 2 (replaces awkward long stilts) */}
      <g>
        <ellipse cx="542" cy="322" rx="44" ry="6" fill="#000000" opacity="var(--shadow-opacity)" />
        <rect x="512" y="316" width="14" height="6" rx="3" fill="var(--cable)" />
        <rect x="558" y="316" width="14" height="6" rx="3" fill="var(--cable)" />
        <rect
          x="502"
          y="284"
          width="80"
          height="34"
          rx="10"
          fill="url(#pd-dock-metal)"
          stroke="var(--hw-stroke)"
          strokeWidth="1.5"
        />
        <line x1="514" y1="289" x2="570" y2="289" stroke="var(--sheen)" strokeWidth="1.8" strokeLinecap="round" />
        <rect x="524" y="300" width="36" height="4" rx="2" fill="var(--hero-detail)" opacity="0.55" />
      </g>

      {/* Staggered companion pods: back Pod 2 seated on riser, then foreground Pod 1 & Pod 3 */}
      <MiniPod
        id="pod2"
        x={542}
        y={250}
        w={78}
        h={60}
        tilt={0}
        standHeight={6}
        antenna
        awake={awake.pod2}
        hop={hops.pod2}
        onToggle={() => onTogglePod("pod2")}
      />
      <MiniPod
        id="pod1"
        x={96}
        y={300}
        w={76}
        h={58}
        tilt={-4}
        awake={awake.pod1}
        hop={hops.pod1}
        onToggle={() => onTogglePod("pod1")}
      />
      <MiniPod
        id="pod3"
        x={514}
        y={312}
        w={62}
        h={46}
        tilt={5}
        zSide="right"
        awake={awake.pod3}
        hop={hops.pod3}
        onToggle={() => onTogglePod("pod3")}
      />

      {/* Transient electric-mint wake sparks at cable jacks */}
      {sparks.map((s) => (
        <g key={s.id} transform={`translate(${s.x}, ${s.y})`} filter="url(#pd-mint-glow)" className="pointer-events-none">
          {[0, 60, 120, 180, 240, 300].map((deg, idx) => (
            <line
              key={deg}
              x1="4"
              y1="0"
              x2="13"
              y2="0"
              transform={`rotate(${deg + (idx % 2) * 14})`}
              stroke={idx % 2 === 0 ? "#6ee7a0" : "#ffffff"}
              strokeWidth="2"
              strokeLinecap="round"
              className="pd-spark-pop"
            />
          ))}
        </g>
      ))}
    </g>
  );
}
