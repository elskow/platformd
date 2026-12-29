export function StudioDefs() {
  return (
    <defs>
      {/* Brushed Hero chassis gradient */}
      <linearGradient id="pd-hero-shell" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stopColor="var(--hero-top)" />
        <stop offset="48%" stopColor="var(--hero-mid)" />
        <stop offset="100%" stopColor="var(--hero-bot)" />
      </linearGradient>

      {/* Brushed Hero articulated arm gradient (userSpaceOnUse avoids zero-width line bbox fallback) */}
      <linearGradient id="pd-arm-shell" gradientUnits="userSpaceOnUse" x1="0" y1="-56" x2="0" y2="56">
        <stop offset="0%" stopColor="var(--hero-top)" />
        <stop offset="52%" stopColor="var(--hero-mid)" />
        <stop offset="100%" stopColor="var(--hero-bot)" />
      </linearGradient>

      {/* Sleek metallic Base Patch Dock gradient */}
      <linearGradient id="pd-dock-metal" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stopColor="var(--dock-top)" />
        <stop offset="32%" stopColor="var(--dock-mid)" />
        <stop offset="100%" stopColor="var(--dock-bot)" />
      </linearGradient>

      {/* Companion mini-pod shell gradient */}
      <linearGradient id="pd-pod-shell" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stopColor="var(--pod-top)" />
        <stop offset="45%" stopColor="var(--pod-mid)" />
        <stop offset="100%" stopColor="var(--pod-bot)" />
      </linearGradient>

      {/* 3D sculpted tangerine-to-amber horn gradient */}
      <linearGradient id="pd-horn-grad" x1="0" y1="0" x2="0.4" y2="1">
        <stop offset="0%" stopColor="#fdba74" />
        <stop offset="45%" stopColor="#fb923c" />
        <stop offset="100%" stopColor="#ea580c" />
      </linearGradient>

      {/* Diagonal smoked-glass OLED reflection */}
      <linearGradient id="pd-glass-sheen" x1="0" y1="0" x2="1" y2="1">
        <stop offset="0%" stopColor="#ffffff" stopOpacity="0.16" />
        <stop offset="36%" stopColor="#ffffff" stopOpacity="0.04" />
        <stop offset="50%" stopColor="#ffffff" stopOpacity="0" />
        <stop offset="100%" stopColor="#ffffff" stopOpacity="0.05" />
      </linearGradient>

      {/* Subtle OLED scanlines */}
      <pattern id="pd-scanlines" width="4" height="4" patternUnits="userSpaceOnUse">
        <line x1="0" y1="0" x2="4" y2="0" stroke="#ffffff" strokeWidth="0.6" strokeOpacity="0.045" />
      </pattern>

      {/* Soft studio spotlight under the rig */}
      <radialGradient id="pd-floor-glow" cx="50%" cy="50%" r="50%">
        <stop offset="0%" stopColor="var(--spot-color)" stopOpacity="0.12" />
        <stop offset="60%" stopColor="var(--spot-color)" stopOpacity="0.04" />
        <stop offset="100%" stopColor="var(--spot-color)" stopOpacity="0" />
      </radialGradient>

      {/* Studio floor reflection vertical fade mask */}
      <linearGradient id="pd-refl-mask-grad" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stopColor="#ffffff" stopOpacity="0.32" />
        <stop offset="52%" stopColor="#ffffff" stopOpacity="0.08" />
        <stop offset="100%" stopColor="#ffffff" stopOpacity="0" />
      </linearGradient>
      <mask id="pd-refl-mask">
        <rect x="20" y="332" width="600" height="84" fill="url(#pd-refl-mask-grad)" />
      </mask>

      {/* Bounded electric-mint glow filter for OLED eyes, LEDs & pulses */}
      <filter id="pd-mint-glow" x="-45%" y="-45%" width="190%" height="190%">
        <feGaussianBlur in="SourceGraphic" stdDeviation="2.4" result="blur" />
        <feMerge>
          <feMergeNode in="blur" />
          <feMergeNode in="SourceGraphic" />
        </feMerge>
      </filter>

      {/* Tighter glow for small pod LEDs */}
      <filter id="pd-led-glow" x="-80%" y="-80%" width="260%" height="260%">
        <feGaussianBlur in="SourceGraphic" stdDeviation="1.8" result="blur" />
        <feMerge>
          <feMergeNode in="blur" />
          <feMergeNode in="SourceGraphic" />
        </feMerge>
      </filter>

      {/* Hero screen clip */}
      <clipPath id="pd-hero-oled-clip">
        <rect x="-57" y="-42" width="114" height="82" rx="24" />
      </clipPath>
    </defs>
  );
}
