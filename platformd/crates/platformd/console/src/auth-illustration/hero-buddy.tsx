import { HeroBackArms, HeroFrontArms } from "./hero-arms";
import { HeroFace } from "./hero-face";
import type { BuddyExpression } from "./types";

interface HeroBuddyProps {
  expression: BuddyExpression;
  hopCount: number;
  errorKey: number;
  onPoke: () => void;
}

export function HeroBuddy({ expression, hopCount, errorKey, onPoke }: HeroBuddyProps) {
  const motionClass =
    expression === "oops"
      ? "pd-hero-shake"
      : hopCount > 0
        ? "pd-hero-hop"
        : expression === "idle" || expression === "curious"
          ? "pd-hero-float"
          : "";
  const motionKey = expression === "oops" ? `oops-${errorKey}` : `hop-${hopCount}`;

  return (
    <g transform="translate(320, 200)">
      {/* Grounded contact shadows on top of Base Patch Dock deck (y = 84) */}
      <ellipse cx="-34" cy="84" rx="22" ry="4" fill="#000000" opacity="var(--shadow-opacity)" />
      <ellipse cx="34" cy="84" rx="22" ry="4" fill="#000000" opacity="var(--shadow-opacity)" />
      <ellipse cx="0" cy="84" rx="54" ry="5.5" fill="#000000" opacity="var(--shadow-soft)" />

      <g
        role="button"
        tabIndex={0}
        aria-label="Daemon Buddy"
        onClick={onPoke}
        onKeyDown={(e) => {
          if (e.key === "Enter" || e.key === " ") {
            e.preventDefault();
            onPoke();
          }
        }}
        className="cursor-pointer outline-none"
      >
        <rect x="-106" y="-102" width="212" height="194" fill="transparent" />

        <g key={motionKey} className={motionClass}>
          {/* Integrated organic tangerine horns (subtle depth parallax) */}
          <g className="pd-parallax-back">
            <path
              d="M -44 -42 C -64 -58 -61 -86 -41 -95 C -33 -77 -24 -64 -12 -56 Z"
              fill="url(#pd-horn-grad)"
              stroke="#c2410c"
              strokeWidth="1.2"
              strokeOpacity="0.4"
              strokeLinejoin="round"
            />
            <path
              d="M 44 -42 C 64 -58 61 -86 41 -95 C 33 -77 24 -64 12 -56 Z"
              fill="url(#pd-horn-grad)"
              stroke="#c2410c"
              strokeWidth="1.2"
              strokeOpacity="0.4"
              strokeLinejoin="round"
            />
            <path
              d="M -42 -83 C -49 -75 -49 -64 -44 -56"
              stroke="#ffedd5"
              strokeWidth="3"
              strokeLinecap="round"
              fill="none"
              opacity="0.48"
            />
            <path
              d="M 42 -83 C 49 -75 49 -64 44 -56"
              stroke="#ffedd5"
              strokeWidth="3"
              strokeLinecap="round"
              fill="none"
              opacity="0.48"
            />

            {expression === "oops" ? (
              <g stroke="#fb923c" strokeWidth="2.6" strokeLinecap="round">
                <line x1="60" y1="-88" x2="68" y2="-97" />
                <line x1="66" y1="-77" x2="77" y2="-79" />
                <line x1="49" y1="-96" x2="52" y2="-106" />
              </g>
            ) : null}
          </g>

          {/* Sculpted slightly-splayed grounded feet */}
          <g transform="translate(-34, 73) rotate(-5)">
            <rect
              x="-18"
              y="-11"
              width="36"
              height="22"
              rx="11"
              fill="url(#pd-hero-shell)"
              stroke="var(--hero-stroke)"
              strokeWidth="1.6"
            />
            <line x1="-8" y1="7" x2="8" y2="7" stroke="var(--hero-detail)" strokeWidth="1.8" strokeLinecap="round" opacity="0.55" />
          </g>
          <g transform="translate(34, 73) rotate(5)">
            <rect
              x="-18"
              y="-11"
              width="36"
              height="22"
              rx="11"
              fill="url(#pd-hero-shell)"
              stroke="var(--hero-stroke)"
              strokeWidth="1.6"
            />
            <line x1="-8" y1="7" x2="8" y2="7" stroke="var(--hero-detail)" strokeWidth="1.8" strokeLinecap="round" opacity="0.55" />
          </g>

          {/* Side-mounted arms BEHIND chassis so shoulders emerge naturally from the flanks */}
          <HeroBackArms expression={expression} />

          {/* Compact sculpted chassis */}
          <rect
            x="-76"
            y="-62"
            width="152"
            height="128"
            rx="40"
            fill="url(#pd-hero-shell)"
            stroke="var(--hero-stroke)"
            strokeWidth="1.8"
          />

          {/* Top machined chamfer specular highlight */}
          <line
            x1="-38"
            y1="-55"
            x2="38"
            y2="-55"
            stroke="var(--hero-sheen)"
            strokeWidth="2.8"
            strokeLinecap="round"
          />

          {/* Recessed side vent slots */}
          <g fill="var(--hero-detail)">
            <rect x="-69" y="-20" width="4.5" height="9" rx="2.2" />
            <rect x="-69" y="-6" width="4.5" height="9" rx="2.2" />
            <rect x="64.5" y="-20" width="4.5" height="9" rx="2.2" />
            <rect x="64.5" y="-6" width="4.5" height="9" rx="2.2" />
          </g>

          {/* Subtle chin indicator strip */}
          <g transform="translate(0, 52)">
            <rect x="-13" y="-1.8" width="11" height="3.2" rx="1.6" fill="#6ee7a0" filter="url(#pd-led-glow)" />
            <rect x="1.5" y="-1.8" width="4.5" height="3.2" rx="1.6" fill="var(--hero-detail)" />
            <rect x="9" y="-1.8" width="3.5" height="3.2" rx="1.6" fill="var(--hero-detail)" />
          </g>

          {/* Recessed smoked-glass OLED faceplate */}
          <rect
            x="-57"
            y="-42"
            width="114"
            height="82"
            rx="24"
            fill="var(--screen-bg)"
            stroke="var(--screen-bezel)"
            strokeWidth="2.1"
          />

          <g clipPath="url(#pd-hero-oled-clip)">
            <rect x="-57" y="-42" width="114" height="82" fill="url(#pd-scanlines)" />
            <ellipse
              cx="0"
              cy="0"
              rx="42"
              ry="22"
              fill="#6ee7a0"
              opacity={expression === "hiding" ? 0.04 : 0.09}
            />
            <HeroFace expression={expression} />
            <rect x="-57" y="-42" width="114" height="82" fill="url(#pd-glass-sheen)" className="pointer-events-none" />
          </g>

          {/* Only eye-covering forearms wrap across the front of the OLED */}
          <HeroFrontArms expression={expression} />
        </g>
      </g>
    </g>
  );
}
