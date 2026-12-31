import { useBranding } from "@/lib/branding";

export function BrandMark({ className = "size-6" }: { className?: string }) {
  const branding = useBranding();

  if (branding.has_logo) {
    return (
      <img
        src={`/api/branding/logo?v=${branding.revision}`}
        alt=""
        className={`shrink-0 rounded-[5px] object-contain ${className}`}
      />
    );
  }

  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 32 32"
      fill="none"
      aria-hidden="true"
      focusable="false"
      className={`shrink-0 motion-safe:transition-transform motion-safe:duration-200 motion-safe:ease-[cubic-bezier(0.34,1.56,0.64,1)] group-hover:-rotate-6 group-hover:scale-105 ${className}`}
    >
      <path d="M 9.2 10.2 C 6.2 7.8 6.4 3.8 9.2 2.4 C 10.6 4.8 12.2 6.8 14.2 8.2 Z" fill="#fb923c" />
      <path d="M 22.8 10.2 C 25.8 7.8 25.6 3.8 22.8 2.4 C 21.4 4.8 19.8 6.8 17.8 8.2 Z" fill="#fb923c" />
      <rect className="fill-[#1d1d1a] dark:fill-[#f4f3ef]" x="8.5" y="25.5" width="4.8" height="4" rx="2" />
      <rect className="fill-[#1d1d1a] dark:fill-[#f4f3ef]" x="18.7" y="25.5" width="4.8" height="4" rx="2" />
      <rect className="fill-[#1d1d1a] dark:fill-[#f4f3ef]" x="3.5" y="7.5" width="25" height="19.5" rx="6.5" />
      <rect
        className="fill-[#0f0f0d] stroke-[#3a3a35] stroke-[0.75] dark:fill-[#141412] dark:stroke-transparent"
        x="6.5"
        y="10.5"
        width="19"
        height="13.5"
        rx="4"
      />
      <g className="pd-brand-mark-eye">
        <circle cx="12" cy="16.2" r="2.2" fill="#6ee7a0" />
        <circle cx="12.7" cy="15.5" r="0.7" fill="#ffffff" />
      </g>
      <path
        d="M 17.6 16.8 C 18.4 14.8 20.6 14.8 21.4 16.8"
        stroke="#6ee7a0"
        strokeWidth="2.2"
        strokeLinecap="round"
        fill="none"
      />
      <path
        d="M 14 20.3 C 15.1 21.5 16.9 21.5 18 20.3"
        stroke="#f4f3ef"
        strokeWidth="1.65"
        strokeLinecap="round"
        fill="none"
      />
      <circle cx="9.2" cy="19.5" r="0.95" fill="#fb923c" opacity="0.85" />
      <circle cx="22.8" cy="19.5" r="0.95" fill="#fb923c" opacity="0.85" />
    </svg>
  );
}
