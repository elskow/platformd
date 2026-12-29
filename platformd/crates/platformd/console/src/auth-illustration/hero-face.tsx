import type { BuddyExpression } from "./types";

export function HeroFace({ expression }: { expression: BuddyExpression }) {
  return (
    <g className="pd-look-layer">
      {/* Warm cheek pips */}
      <circle
        cx="-40"
        cy="15"
        r="4.6"
        fill="#fb923c"
        opacity={expression === "hiding" || expression === "happy" ? 0.92 : 0.72}
      />
      <circle
        cx="40"
        cy="15"
        r="4.6"
        fill="#fb923c"
        opacity={expression === "hiding" || expression === "happy" ? 0.92 : 0.72}
      />

      {expression === "idle" ? (
        <>
          <g filter="url(#pd-mint-glow)">
            <g className="pd-idle-blink">
              <circle cx="-23" cy="-2" r="12.5" fill="#6ee7a0" />
              <circle cx="-18" cy="-6.5" r="3.8" fill="#ffffff" />
            </g>
            <path
              d="M 11 2 C 16 -10 30 -10 35 2"
              stroke="#6ee7a0"
              strokeWidth="10.5"
              strokeLinecap="round"
              fill="none"
            />
          </g>
          <path
            d="M -10.5 20 C -4.5 28 4.5 28 10.5 20"
            stroke="#f4f3ef"
            strokeWidth="6.2"
            strokeLinecap="round"
            fill="none"
          />
        </>
      ) : null}

      {expression === "curious" ? (
        <>
          <g filter="url(#pd-mint-glow)">
            <circle cx="-23" cy="-2" r="12.5" fill="#6ee7a0" />
            <circle cx="-18" cy="-6.5" r="3.8" fill="#ffffff" />
            <circle cx="23" cy="-2" r="12.5" fill="#6ee7a0" />
            <circle cx="28" cy="-6.5" r="3.8" fill="#ffffff" />
          </g>
          <path
            d="M -9 20.5 C -3.5 27.5 3.5 27.5 9 20.5"
            stroke="#f4f3ef"
            strokeWidth="6"
            strokeLinecap="round"
            fill="none"
          />
        </>
      ) : null}

      {expression === "hiding" ? (
        <>
          <path
            d="M -33 0 C -27.5 6.5 -18.5 6.5 -13 0"
            stroke="#6ee7a0"
            strokeWidth="7"
            strokeLinecap="round"
            fill="none"
          />
          <path
            d="M 13 0 C 18.5 6.5 27.5 6.5 33 0"
            stroke="#6ee7a0"
            strokeWidth="7"
            strokeLinecap="round"
            fill="none"
          />
          <path
            d="M -7 21.5 C -2.5 25 2.5 25 7 21.5"
            stroke="#f4f3ef"
            strokeWidth="5.4"
            strokeLinecap="round"
            fill="none"
          />
        </>
      ) : null}

      {expression === "peeking" ? (
        <>
          <path
            d="M -33 0 C -27.5 6.5 -18.5 6.5 -13 0"
            stroke="#6ee7a0"
            strokeWidth="7"
            strokeLinecap="round"
            fill="none"
          />
          <g filter="url(#pd-mint-glow)">
            <circle cx="23" cy="-2" r="12.5" fill="#6ee7a0" />
            <circle cx="27" cy="-6" r="3.8" fill="#ffffff" />
          </g>
          <path
            d="M -4.5 22 C 2 26.5 9 23.5 12.5 18.5"
            stroke="#f4f3ef"
            strokeWidth="5.8"
            strokeLinecap="round"
            fill="none"
          />
        </>
      ) : null}

      {expression === "happy" ? (
        <>
          <g filter="url(#pd-mint-glow)">
            <path
              d="M -35 2 C -29 -10 -17 -10 -11 2"
              stroke="#6ee7a0"
              strokeWidth="10.5"
              strokeLinecap="round"
              fill="none"
            />
            <path
              d="M 11 2 C 17 -10 29 -10 35 2"
              stroke="#6ee7a0"
              strokeWidth="10.5"
              strokeLinecap="round"
              fill="none"
            />
          </g>
          <path d="M -13.5 17 H 13.5 C 13.5 28 7.5 33 0 33 C -7.5 33 -13.5 28 -13.5 17 Z" fill="#f4f3ef" />
          <path
            d="M -6.8 27.2 C -3 24 3 24 6.8 27.2 C 4.5 30.5 2.2 31.8 0 31.8 C -2.2 31.8 -4.5 30.5 -6.8 27.2 Z"
            fill="#fb923c"
          />
        </>
      ) : null}

      {expression === "oops" ? (
        <>
          <g filter="url(#pd-mint-glow)">
            <circle cx="-23" cy="-1" r="13" fill="#6ee7a0" />
            <circle cx="-19" cy="-5" r="3.8" fill="#ffffff" />
            <circle cx="23" cy="-1" r="9.5" fill="#6ee7a0" />
            <circle cx="26" cy="-4.2" r="2.9" fill="#ffffff" />
          </g>
          <path
            d="M -11.5 22 Q -5.8 17.5 0 22 T 11.5 22"
            stroke="#f4f3ef"
            strokeWidth="5.8"
            strokeLinecap="round"
            fill="none"
          />
        </>
      ) : null}
    </g>
  );
}
