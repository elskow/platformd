export function PeekingBuddy({ className = "" }: { className?: string }) {
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 156 88"
      fill="none"
      aria-hidden="true"
      focusable="false"
      className={`pointer-events-auto select-none overflow-visible motion-safe:transition-transform motion-safe:duration-200 motion-safe:ease-[cubic-bezier(0.34,1.56,0.64,1)] hover:-translate-y-1 ${className}`}
    >
      <defs>
        <linearGradient id="pd-peek-shell" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" className="[stop-color:#2b2b27] dark:[stop-color:#faf9f5]" />
          <stop offset="100%" className="[stop-color:#141412] dark:[stop-color:#e2dfd7]" />
        </linearGradient>
        <linearGradient id="pd-peek-horn" x1="0" y1="0" x2="0.4" y2="1">
          <stop offset="0%" stopColor="#fdba74" />
          <stop offset="50%" stopColor="#fb923c" />
          <stop offset="100%" stopColor="#ea580c" />
        </linearGradient>
      </defs>

      {/* Right cheeky Peace-Sign arm emerging cleanly from behind the right cheek */}
      <g>
        <path
          d="M 106 60 C 122 60, 130 50, 133 36"
          stroke="none"
          className="stroke-[#111110] dark:stroke-[#57554e]"
          strokeWidth="12.5"
          strokeLinecap="round"
        />
        <g transform="translate(133, 36) rotate(12)" className="fill-[#111110] dark:fill-[#57554e]" stroke="none">
          <ellipse cx="0" cy="-2" rx="7.5" ry="6.8" />
          <rect x="-6.2" y="-19.5" width="4.6" height="14.5" rx="2.3" transform="rotate(-17 -4 -7)" />
          <rect x="0.8" y="-20.5" width="4.6" height="15.5" rx="2.3" transform="rotate(14 3 -7)" />
        </g>

        <path
          d="M 106 60 C 122 60, 130 50, 133 36"
          stroke="url(#pd-peek-shell)"
          strokeWidth="9.5"
          strokeLinecap="round"
        />
        <g transform="translate(133, 36) rotate(12)" fill="url(#pd-peek-shell)">
          <ellipse cx="0" cy="-2" rx="6" ry="5.5" />
          <rect x="-5.4" y="-18.5" width="3.2" height="13.5" rx="1.6" transform="rotate(-17 -4 -7)" />
          <rect x="1.4" y="-19.5" width="3.2" height="14.5" rx="1.6" transform="rotate(14 3 -7)" />
          <circle cx="4.8" cy="-4.5" r="2.2" />
          <circle cx="6.2" cy="-2" r="2" />
        </g>
      </g>

      {/* Curved tangerine horns */}
      <path
        d="M 48 36 C 35 26, 36 10, 48 5 C 54 15, 60 23, 68 28 Z"
        fill="url(#pd-peek-horn)"
        stroke="#c2410c"
        strokeWidth="1"
        strokeOpacity="0.4"
      />
      <path
        d="M 96 36 C 109 26, 108 10, 96 5 C 90 15, 84 23, 76 28 Z"
        fill="url(#pd-peek-horn)"
        stroke="#c2410c"
        strokeWidth="1"
        strokeOpacity="0.4"
      />
      <path d="M 48 11 C 43 16, 43 23, 46 28" stroke="#ffedd5" strokeWidth="2.2" strokeLinecap="round" opacity="0.55" />
      <path d="M 96 11 C 101 16, 101 23, 98 28" stroke="#ffedd5" strokeWidth="2.2" strokeLinecap="round" opacity="0.55" />

      {/* Peeking upper rounded shell clipped cleanly along the browser top bezel (y = 82) */}
      <rect
        x="26"
        y="24"
        width="92"
        height="64"
        rx="26"
        fill="url(#pd-peek-shell)"
        className="stroke-[#111110] stroke-[1.6] dark:stroke-[#57554e]"
      />
      <line x1="48" y1="29" x2="96" y2="29" stroke="#ffffff" strokeWidth="2" strokeLinecap="round" opacity="0.22" />

      {/* Recessed smoked-glass OLED screen */}
      <rect
        x="37"
        y="36"
        width="70"
        height="48"
        rx="15"
        fill="#0f0f0d"
        stroke="#2f2e2a"
        strokeWidth="1.5"
      />

      {/* Signature cheeky peeking face */}
      <circle cx="48" cy="67" r="3" fill="#fb923c" opacity="0.82" />
      <circle cx="96" cy="67" r="3" fill="#fb923c" opacity="0.82" />
      <circle cx="57" cy="57" r="7.5" fill="#6ee7a0" />
      <circle cx="59.8" cy="54.2" r="2.3" fill="#ffffff" />
      <path
        d="M 79 59.5 C 82 51.5, 91 51.5, 94 59.5"
        stroke="#6ee7a0"
        strokeWidth="6.4"
        strokeLinecap="round"
        fill="none"
      />
      <path
        d="M 66 69.5 C 70 74, 74 74, 78 69.5"
        stroke="#f4f3ef"
        strokeWidth="3.8"
        strokeLinecap="round"
        fill="none"
      />

      {/* Left hand gripping playfully over the top bezel rim */}
      <g transform="translate(36, 80)">
        <rect
          x="-11"
          y="-7"
          width="22"
          height="13"
          rx="6.5"
          fill="url(#pd-peek-shell)"
          className="stroke-[#111110] stroke-[1.5] dark:stroke-[#57554e]"
        />
        <line x1="-4" y1="-3" x2="-4" y2="2" stroke="#75736c" strokeWidth="1.4" strokeLinecap="round" opacity="0.55" />
        <line x1="2" y1="-3" x2="2" y2="2" stroke="#75736c" strokeWidth="1.4" strokeLinecap="round" opacity="0.55" />
      </g>
    </svg>
  );
}
