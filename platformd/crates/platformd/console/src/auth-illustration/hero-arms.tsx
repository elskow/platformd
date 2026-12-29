import type { BuddyExpression } from "./types";

type HandPose = "peace" | "open" | "hip" | "palm";

interface SideArmConfig {
  path: string;
  wrist: [number, number];
  handTilt: number;
  pose: HandPose;
  sway?: boolean;
}

// Left-side local coordinate system (chassis edge is around x = -76, center is 0).
// Right arms mirror horizontally via scale(-1, 1) for exact symmetry.
const PEACE_ARM: SideArmConfig = {
  path: "M -66 10 C -92 14, -104 4, -108 -18",
  wrist: [-108, -18],
  handTilt: -10,
  pose: "peace",
  sway: true,
};

const HIP_ARM: SideArmConfig = {
  path: "M -66 10 C -98 18, -98 38, -74 44",
  wrist: [-74, 44],
  handTilt: 112,
  pose: "hip",
};

const WAVE_ARM: SideArmConfig = {
  path: "M -66 10 C -96 10, -110 -4, -115 -26",
  wrist: [-115, -26],
  handTilt: -18,
  pose: "open",
  sway: true,
};

const CHEER_ARM: SideArmConfig = {
  path: "M -66 8 C -94 0, -106 -18, -108 -42",
  wrist: [-108, -42],
  handTilt: -12,
  pose: "open",
};

const SHRUG_ARM: SideArmConfig = {
  path: "M -66 12 C -96 28, -112 18, -116 -6",
  wrist: [-116, -6],
  handTilt: -26,
  pose: "open",
};

function HandGeometry({ pose, fill, strokeWidth = 0 }: { pose: HandPose; fill: string; strokeWidth?: number }) {
  const stroke = strokeWidth > 0 ? fill : undefined;
  const sProps = stroke ? { stroke, strokeWidth, strokeLinecap: "round" as const, strokeLinejoin: "round" as const } : {};

  if (pose === "peace") {
    return (
      <g fill={fill} {...sProps}>
        {/* Palm */}
        <ellipse cx="0" cy="-4" rx="10.2" ry="9.2" />
        {/* V-spread peace fingers */}
        <rect x="-8.6" y="-27.5" width="6.2" height="20" rx="3.1" transform="rotate(-17 -5.5 -10)" />
        <rect x="0.8" y="-28.5" width="6.2" height="21" rx="3.1" transform="rotate(14 3.9 -10)" />
        {/* Curled ring/pinky knuckles */}
        <circle cx="-7.8" cy="-8.5" r="3.4" />
        <circle cx="-9.8" cy="-4.5" r="3" />
        {/* Tucked thumb across palm */}
        <rect x="-1" y="-10.5" width="11" height="5.4" rx="2.7" transform="rotate(18 4.5 -7.8)" />
      </g>
    );
  }

  if (pose === "open") {
    return (
      <g fill={fill} {...sProps}>
        <ellipse cx="0" cy="-5" rx="10.5" ry="9.6" />
        {/* 3 softly fanned friendly fingers */}
        <rect x="-9.6" y="-25" width="5.6" height="17" rx="2.8" transform="rotate(-22 -6.8 -10)" />
        <rect x="-2.8" y="-27.5" width="5.8" height="19" rx="2.9" />
        <rect x="4" y="-24.5" width="5.6" height="16.5" rx="2.8" transform="rotate(20 6.8 -10)" />
        {/* Angled thumb */}
        <rect x="5" y="-11" width="12.5" height="5.4" rx="2.7" transform="rotate(-32 8 -8)" />
      </g>
    );
  }

  if (pose === "palm") {
    return (
      <g fill={fill} {...sProps}>
        {/* Soft scalloped cupped hand covering eye */}
        <ellipse cx="0" cy="-6" rx="12.5" ry="11.5" />
        <rect x="-10.2" y="-22" width="6.6" height="15" rx="3.3" transform="rotate(-6 -7 -12)" />
        <rect x="-3.4" y="-23.5" width="6.8" height="16.5" rx="3.4" />
        <rect x="3.6" y="-21.5" width="6.4" height="14.5" rx="3.2" transform="rotate(8 6.8 -12)" />
        <rect x="6.5" y="-11" width="10.5" height="5.8" rx="2.9" transform="rotate(-24 10 -8)" />
      </g>
    );
  }

  // Relaxed compact hand-on-hip pose
  return (
    <g fill={fill} {...sProps}>
      <ellipse cx="0" cy="-3" rx="9.2" ry="8.4" />
      <rect x="-6.5" y="-12" width="13" height="8" rx="4" />
      <circle cx="7.5" cy="-4.5" r="3.8" />
    </g>
  );
}

function HandCreases({ pose }: { pose: HandPose }) {
  if (pose === "peace") {
    return (
      <path
        d="M -2.5 -4.5 Q 2 -2.5 5.5 -4.5"
        stroke="var(--hero-detail)"
        strokeWidth="1.5"
        strokeLinecap="round"
        fill="none"
        opacity="0.7"
      />
    );
  }
  if (pose === "palm") {
    return (
      <g stroke="var(--hero-detail)" strokeWidth="1.5" strokeLinecap="round" opacity="0.62">
        <line x1="-3.4" y1="-19.5" x2="-3.4" y2="-13" />
        <line x1="3.4" y1="-19.5" x2="3.4" y2="-13" />
      </g>
    );
  }
  return null;
}

function SideArm({ side, config }: { side: "left" | "right"; config: SideArmConfig }) {
  const [wx, wy] = config.wrist;
  const mirror = side === "right" ? "scale(-1, 1)" : undefined;
  const handNode = (fill: string, strokeWidth = 0) => (
    <g transform={`translate(${wx}, ${wy})`}>
      <g className={config.sway ? "pd-peace-sway" : undefined} style={{ transformOrigin: "0px 0px" }}>
        <g transform={`rotate(${config.handTilt})`}>
          <HandGeometry pose={config.pose} fill={fill} strokeWidth={strokeWidth} />
          {strokeWidth === 0 ? <HandCreases pose={config.pose} /> : null}
        </g>
      </g>
    </g>
  );

  return (
    <g transform={mirror}>
      {/* Outer contour pass */}
      <path
        d={config.path}
        fill="none"
        stroke="var(--hero-stroke)"
        strokeWidth="17.2"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      {handNode("var(--hero-stroke)", 3.4)}

      {/* Seamless fill pass */}
      <path
        d={config.path}
        fill="none"
        stroke="url(#pd-arm-shell)"
        strokeWidth="13.6"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <path
        d={config.path}
        fill="none"
        stroke="var(--arm-sheen)"
        strokeWidth="1.8"
        strokeLinecap="round"
        strokeDasharray="16 80"
        strokeDashoffset="-6"
      />
      {handNode("url(#pd-arm-shell)")}
    </g>
  );
}

function BackUpperStub({ side }: { side: "left" | "right" }) {
  const mirror = side === "right" ? "scale(-1, 1)" : undefined;
  // Tucked cleanly behind the rounded side flank so wrap-around forearm has real depth
  return (
    <g transform={mirror}>
      <path
        d="M -66 10 L -85 16"
        fill="none"
        stroke="var(--hero-stroke)"
        strokeWidth="17.2"
        strokeLinecap="round"
      />
      <path
        d="M -66 10 L -85 16"
        fill="none"
        stroke="url(#pd-arm-shell)"
        strokeWidth="13.6"
        strokeLinecap="round"
      />
    </g>
  );
}

function FrontWrapForearm({ side }: { side: "left" | "right" }) {
  const mirror = side === "right" ? "scale(-1, 1)" : undefined;
  const path = "M -85 16 C -75 18, -54 11, -30 3";
  const wrist: [number, number] = [-30, 3];
  const tilt = 42;

  return (
    <g transform={mirror}>
      <path
        d={path}
        fill="none"
        stroke="var(--hero-stroke)"
        strokeWidth="17.2"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <g transform={`translate(${wrist[0]}, ${wrist[1]}) rotate(${tilt})`}>
        <HandGeometry pose="palm" fill="var(--hero-stroke)" strokeWidth={3.4} />
      </g>

      <path
        d={path}
        fill="none"
        stroke="url(#pd-arm-shell)"
        strokeWidth="13.6"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <g transform={`translate(${wrist[0]}, ${wrist[1]}) rotate(${tilt})`}>
        <HandGeometry pose="palm" fill="url(#pd-arm-shell)" />
        <HandCreases pose="palm" />
      </g>
    </g>
  );
}

function resolveSideArms(expression: BuddyExpression): {
  left: SideArmConfig | "wrap";
  right: SideArmConfig | "wrap";
} {
  switch (expression) {
    case "curious":
      return { left: WAVE_ARM, right: HIP_ARM };
    case "hiding":
      return { left: "wrap", right: "wrap" };
    case "peeking":
      return { left: "wrap", right: PEACE_ARM };
    case "happy":
      return { left: CHEER_ARM, right: CHEER_ARM };
    case "oops":
      return { left: SHRUG_ARM, right: SHRUG_ARM };
    case "idle":
    default:
      return { left: PEACE_ARM, right: HIP_ARM };
  }
}

/** Rendered BEFORE the chassis so shoulders emerge naturally from behind the flanks. */
export function HeroBackArms({ expression }: { expression: BuddyExpression }) {
  const { left, right } = resolveSideArms(expression);
  return (
    <g>
      {left === "wrap" ? <BackUpperStub side="left" /> : <SideArm side="left" config={left} />}
      {right === "wrap" ? <BackUpperStub side="right" /> : <SideArm side="right" config={right} />}
    </g>
  );
}

/** Rendered AFTER the OLED screen so only eye-covering forearms wrap across the front. */
export function HeroFrontArms({ expression }: { expression: BuddyExpression }) {
  const { left, right } = resolveSideArms(expression);
  if (left !== "wrap" && right !== "wrap") return null;
  return (
    <g className="pointer-events-none">
      {left === "wrap" ? <FrontWrapForearm side="left" /> : null}
      {right === "wrap" ? <FrontWrapForearm side="right" /> : null}
    </g>
  );
}
