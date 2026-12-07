import { StrictMode, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { AlertCircle, ArrowRight, Eye, EyeOff, LoaderCircle } from "lucide-react";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import "./styles/theme.css";
import { ThemeToggle, useTheme } from "./theme-toggle";

type Mode = "login" | "setup" | "register";

const MODES: Record<Mode, { title: string; sub: string; submit: string; confirm: boolean; autocomplete: string }> = {
  login: {
    title: "Welcome back",
    sub: "Sign in to your platformd console.",
    submit: "Sign in",
    confirm: false,
    autocomplete: "current-password",
  },
  setup: {
    title: "Create owner account",
    sub: "Set up the first owner for this console.",
    submit: "Create owner account",
    confirm: true,
    autocomplete: "new-password",
  },
  register: {
    title: "Create an account",
    sub: "Register a viewer account for this console.",
    submit: "Create account",
    confirm: true,
    autocomplete: "new-password",
  },
};

function serverMode(): Mode {
  const path = window.location.pathname;
  if (path === "/auth/setup") return "setup";
  if (path === "/auth/register") return "register";
  return "login";
}

interface ModeResponse {
  mode?: Mode;
  redirect?: string;
  register?: boolean;
}

async function postAuth(path: string, body: Record<string, string>): Promise<{ redirect?: string }> {
  const response = await fetch(path, {
    method: "POST",
    headers: {
      "Content-Type": "application/json",
      "X-CSRF-Token": "",
    },
    credentials: "same-origin",
    body: JSON.stringify(body),
  });
  const raw = await response.text();
  const parsed: unknown = raw ? JSON.parse(raw) : {};
  const data = (parsed ?? {}) as { error?: string; retry_after?: number };
  if (!response.ok) {
    throw new Error(data.error ?? "Something went wrong. Try again.");
  }
  return parsed as { redirect?: string };
}

/**
 * Unified 30-degree isometric projection:
 * +X = pipeline axis (down-right)
 * +Y = lateral axis (up-right)
 * +Z = vertical elevation (up)
 */
const ISO_COS = 0.8660254;
const ISO_SIN = 0.5;
const ORIGIN_X = 148;
const ORIGIN_Y = 182;

function projectIso(x: number, y: number, z = 0): [number, number] {
  return [Number((ORIGIN_X + ISO_COS * (x + y)).toFixed(2)), Number((ORIGIN_Y + ISO_SIN * (x - y) - z).toFixed(2))];
}

function isoPts(points: ReadonlyArray<readonly [number, number, number]>): string {
  return points.map(([x, y, z]) => projectIso(x, y, z).join(",")).join(" ");
}

function arcPath(x: number, cy: number, cz: number, r: number, startDeg: number, endDeg: number, steps = 40): string {
  const cmds: string[] = [];
  for (let i = 0; i <= steps; i++) {
    const deg = startDeg + ((endDeg - startDeg) * i) / steps;
    const rad = (deg * Math.PI) / 180;
    const [px, py] = projectIso(x, cy + r * Math.cos(rad), cz + r * Math.sin(rad));
    cmds.push(`${i === 0 ? "M" : "L"} ${px} ${py}`);
  }
  return cmds.join(" ");
}

function extrudedBandPath(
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

/**
 * True 3D isometric ring lying in the YZ plane, tangent to the Z=0 floor at (x, cy, 0).
 * Split along the true isometric depth horizon (theta = 45 deg and 225 deg).
 */
function IsometricPortal({
  x,
  cy = 0,
  cz = 56,
  outerR = 56,
  innerR = 49,
  depth = 6,
  dashed = false,
  layer,
}: {
  x: number;
  cy?: number;
  cz?: number;
  outerR?: number;
  innerR?: number;
  depth?: number;
  dashed?: boolean;
  layer: "back" | "front";
}) {
  const xBack = x - depth / 2;
  const xFront = x + depth / 2;

  // Front half (closer to camera): 45 deg -> 225 deg
  // Back half (farther from camera): 225 deg -> 405 deg
  const startDeg = layer === "front" ? 45 : 225;
  const endDeg = layer === "front" ? 225 : 405;

  const dashProps = dashed ? { strokeDasharray: "4.5 4.5", className: "pd-anim-ring" } : {};

  return (
    <g>
      {layer === "back" ? (
        <>
          {/* Ground contact shadow along the Y axis on Z = 0 */}
          <polygon
            points={isoPts([
              [x - 5, cy - 48, 0],
              [x + 6, cy - 48, 0],
              [x + 6, cy + 48, 0],
              [x - 5, cy + 48, 0],
            ])}
            fill="var(--color-fg)"
            fillOpacity="0.06"
          />

          {/* Isometric floor mounting saddle at (x, cy, 0) */}
          <polygon
            points={isoPts([
              [x - 7, cy - 16, 0],
              [x + 7, cy - 16, 0],
              [x + 7, cy + 16, 0],
              [x - 7, cy + 16, 0],
            ])}
            fill="var(--color-surface-2)"
            className="text-border-strong"
            stroke="currentColor"
            strokeWidth="1"
          />

          {/* YZ coordinate crosshairs inside the ring plane */}
          <polyline
            points={isoPts([
              [x, cy - innerR + 4, cz],
              [x, cy + innerR - 4, cz],
            ])}
            fill="none"
            className="text-border-strong"
            stroke="currentColor"
            strokeWidth="0.75"
            strokeDasharray="2 3"
          />
          <polyline
            points={isoPts([
              [x, cy, cz - innerR + 4],
              [x, cy, cz + innerR - 4],
            ])}
            fill="none"
            className="text-border-strong"
            stroke="currentColor"
            strokeWidth="0.75"
            strokeDasharray="2 3"
          />
        </>
      ) : null}

      {/* 3D extruded ring wall thickness */}
      <path
        d={extrudedBandPath(xBack, xFront, cy, cz, outerR, startDeg, endDeg)}
        fill="var(--color-surface-2)"
        fillOpacity={layer === "front" ? "0.7" : "0.45"}
      />

      {/* Back rim edge */}
      <path
        d={arcPath(xBack, cy, cz, outerR, startDeg, endDeg)}
        fill="none"
        className={layer === "front" ? "text-fg-2" : "text-border-strong"}
        stroke="currentColor"
        strokeWidth="0.95"
        {...dashProps}
      />

      {/* Front outer rim */}
      <path
        d={arcPath(xFront, cy, cz, outerR, startDeg, endDeg)}
        fill="none"
        className={layer === "front" ? "text-fg" : "text-fg-2"}
        stroke="currentColor"
        strokeWidth={layer === "front" ? "1.35" : "1.15"}
        {...dashProps}
      />

      {/* Front inner aperture rim */}
      <path
        d={arcPath(xFront, cy, cz, innerR, startDeg, endDeg)}
        fill="none"
        className={layer === "front" ? "text-fg-2" : "text-border-strong"}
        stroke="currentColor"
        strokeWidth="0.95"
        {...dashProps}
      />

      {/* Cardinal tick marks on the YZ ring face */}
      {(layer === "front" ? [90, 180] : [0, 270]).map((deg) => {
        const rad = (deg * Math.PI) / 180;
        const cos = Math.cos(rad);
        const sin = Math.sin(rad);
        return (
          <polyline
            key={deg}
            points={isoPts([
              [xFront, cy + (innerR - 4) * cos, cz + (innerR - 4) * sin],
              [xFront, cy + (outerR + 3) * cos, cz + (outerR + 3) * sin],
            ])}
            fill="none"
            className="text-fg-2"
            stroke="currentColor"
            strokeWidth="1"
          />
        );
      })}
    </g>
  );
}

function IsometricServiceNode({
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

function RuntimePipelineIllustration({ active }: { active: boolean }) {
  const [flakeTagX, flakeTagY] = projectIso(12, 0, 102);

  return (
    <div className="relative flex h-full w-full items-center justify-center overflow-hidden rounded-2xl border border-border bg-surface-2/65 p-6">
      <style>{`
        @keyframes pd-ring-orbit {
          to { stroke-dashoffset: -36; }
        }
        @keyframes pd-stream-flow {
          to { stroke-dashoffset: -44; }
        }
        @keyframes pd-float-flake {
          0%, 100% { transform: translateY(0px); }
          50% { transform: translateY(-4px); }
        }
        @keyframes pd-chevron-pulse {
          0%, 100% { opacity: 0.25; }
          50% { opacity: 0.95; }
        }
        @keyframes pd-beacon {
          0%, 100% { opacity: 0.45; transform: scale(1); }
          50% { opacity: 1; transform: scale(1.25); }
        }
        @media (prefers-reduced-motion: no-preference) {
          .pd-anim-ring {
            animation: pd-ring-orbit 4.5s linear infinite;
          }
          .pd-anim-stream-1 {
            animation: pd-stream-flow var(--stream-speed, 1.9s) linear infinite;
          }
          .pd-anim-stream-2 {
            animation: pd-stream-flow var(--stream-speed, 1.9s) linear -0.6s infinite;
          }
          .pd-anim-stream-3 {
            animation: pd-stream-flow var(--stream-speed, 1.9s) linear -1.2s infinite;
          }
          .pd-anim-float-flake {
            animation: pd-float-flake 5.4s ease-in-out infinite;
          }
          .pd-anim-chevron-1 {
            animation: pd-chevron-pulse 2.2s ease-in-out 0s infinite;
          }
          .pd-anim-chevron-2 {
            animation: pd-chevron-pulse 2.2s ease-in-out 0.28s infinite;
          }
          .pd-anim-chevron-3 {
            animation: pd-chevron-pulse 2.2s ease-in-out 0.56s infinite;
          }
          .pd-anim-beacon {
            transform-box: fill-box;
            transform-origin: center;
            animation: pd-beacon 2.4s ease-in-out infinite;
          }
        }
      `}</style>

      {/* Soft radial ambient glow */}
      <div
        aria-hidden="true"
        className="pointer-events-none absolute inset-0"
        style={{
          background:
            "radial-gradient(circle at 50% 48%, color-mix(in srgb, var(--color-surface) 75%, transparent) 0%, transparent 68%)",
        }}
      />

      {/* Center Animated Line-Art SVG */}
      <div className="relative z-10 flex w-full items-center justify-center">
        <svg
          viewBox="0 0 680 495"
          className="h-auto w-full max-w-[650px] select-none overflow-visible"
          aria-hidden="true"
          style={{ ["--stream-speed" as string]: active ? "0.6s" : "1.9s" }}
        >
          <defs>
            <linearGradient id="pd-card-fill" x1="0%" y1="0%" x2="0%" y2="100%">
              <stop offset="0%" stopColor="var(--color-surface)" stopOpacity="0.99" />
              <stop offset="100%" stopColor="var(--color-surface-2)" stopOpacity="0.94" />
            </linearGradient>

            <linearGradient id="pd-cube-top" x1="0%" y1="0%" x2="100%" y2="100%">
              <stop offset="0%" stopColor="var(--color-surface)" stopOpacity="1" />
              <stop offset="100%" stopColor="var(--color-surface-2)" stopOpacity="0.96" />
            </linearGradient>

            <pattern id="pd-iso-hatch" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(30)">
              <line
                x1="0"
                y1="0"
                x2="0"
                y2="6"
                stroke="var(--color-border-strong)"
                strokeWidth="1"
                strokeOpacity="0.55"
              />
            </pattern>
          </defs>

          {/* 1. Unified Isometric Ground Plane (Z = 0, centered on Y = 0) */}
          <g>
            <polygon
              points={isoPts([
                [-44, -104, 0],
                [502, -104, 0],
                [502, 104, 0],
                [-44, 104, 0],
              ])}
              fill="var(--color-surface)"
              fillOpacity="0.35"
              className="text-border-strong"
              stroke="currentColor"
              strokeWidth="1"
            />

            {/* Isometric grid lines along +Y (constant X, 78-unit spacing) */}
            {[-44, 34, 112, 190, 268, 346, 424, 502].map((gx) => (
              <polyline
                key={`gx-${gx}`}
                points={isoPts([
                  [gx, -104, 0],
                  [gx, 104, 0],
                ])}
                fill="none"
                className="text-border-strong"
                stroke="currentColor"
                strokeWidth="0.75"
                strokeOpacity="0.45"
              />
            ))}

            {/* Isometric grid lines along +X (constant Y, Y = 0 is the exact centerline) */}
            {[-104, -52, 0, 52, 104].map((gy) => (
              <polyline
                key={`gy-${gy}`}
                points={isoPts([
                  [-44, gy, 0],
                  [502, gy, 0],
                ])}
                fill="none"
                className="text-border-strong"
                stroke="currentColor"
                strokeWidth="0.75"
                strokeOpacity={gy === 0 ? "0.7" : "0.45"}
                strokeDasharray={gy === 0 ? "3 3" : undefined}
              />
            ))}
          </g>

          {/* 2. Portal 1 (Evaluation Gate, X = 96, tangent to floor at Z = 0) — Back Half */}
          <IsometricPortal x={96} cy={0} cz={56} outerR={56} innerR={49} depth={6} layer="back" />

          {/* 3. Flake Shadow & 3D Isometric Flake Artifact (X = 12, Y = 0, Z = 28..80) */}
          <polygon
            points={isoPts([
              [-14, -26, 0],
              [38, -26, 0],
              [38, 26, 0],
              [-14, 26, 0],
            ])}
            fill="var(--color-fg)"
            fillOpacity="0.08"
          />

          <g className="pd-anim-float-flake">
            {/* Leader line & label pill */}
            <line
              x1={flakeTagX}
              y1={flakeTagY - 12}
              x2={flakeTagX}
              y2={flakeTagY + 14}
              className="text-border-strong"
              stroke="currentColor"
              strokeWidth="1"
              strokeDasharray="2 2"
            />
            <rect
              x={flakeTagX - 39}
              y={flakeTagY - 34}
              width="78"
              height="22"
              rx="6"
              fill="var(--color-surface)"
              className="text-border-strong"
              stroke="currentColor"
              strokeWidth="1"
            />
            <text x={flakeTagX} y={flakeTagY - 19.5} textAnchor="middle" className="fill-fg-2 font-mono text-[10px]">
              flake.nix
            </text>

            {/* Top face (Z = 80) */}
            <polygon
              points={isoPts([
                [-14, -26, 80],
                [38, -26, 80],
                [38, 26, 80],
                [-14, 26, 80],
              ])}
              fill="url(#pd-cube-top)"
            />

            {/* Front-left face (Y = -26) */}
            <polygon
              points={isoPts([
                [-14, -26, 80],
                [38, -26, 80],
                [38, -26, 28],
                [-14, -26, 28],
              ])}
              fill="var(--color-surface-2)"
            />
            <polygon
              points={isoPts([
                [-14, -26, 80],
                [38, -26, 80],
                [38, -26, 28],
                [-14, -26, 28],
              ])}
              fill="url(#pd-iso-hatch)"
            />

            {/* Front-right face (X = 38) */}
            <polygon
              points={isoPts([
                [38, -26, 80],
                [38, 26, 80],
                [38, 26, 28],
                [38, -26, 28],
              ])}
              fill="var(--color-surface)"
            />

            {/* Inner ridges */}
            <polyline
              points={isoPts([
                [-14, -26, 80],
                [38, -26, 80],
                [38, 26, 80],
              ])}
              fill="none"
              className="text-fg-2"
              stroke="currentColor"
              strokeWidth="1.15"
              strokeLinejoin="round"
            />
            <polyline
              points={isoPts([
                [38, -26, 80],
                [38, -26, 28],
              ])}
              fill="none"
              className="text-fg-2"
              stroke="currentColor"
              strokeWidth="1.15"
            />

            {/* Outer isometric cube silhouette */}
            <polygon
              points={isoPts([
                [-14, -26, 80],
                [-14, 26, 80],
                [38, 26, 80],
                [38, 26, 28],
                [38, -26, 28],
                [-14, -26, 28],
              ])}
              fill="none"
              className="text-fg"
              stroke="currentColor"
              strokeWidth="1.35"
              strokeLinejoin="round"
            />

            {/* Top-face Nix-inspired geometric lattice */}
            <g className="text-fg-2" stroke="currentColor" strokeWidth="1">
              <polyline
                points={isoPts([
                  [-4, 0, 80],
                  [28, 0, 80],
                ])}
                fill="none"
              />
              <polyline
                points={isoPts([
                  [12, -16, 80],
                  [12, 16, 80],
                ])}
                fill="none"
              />
              <polyline
                points={isoPts([
                  [0, -12, 80],
                  [24, 12, 80],
                ])}
                fill="none"
                strokeDasharray="2 2"
              />
              <polyline
                points={isoPts([
                  [24, -12, 80],
                  [0, 12, 80],
                ])}
                fill="none"
                strokeDasharray="2 2"
              />
            </g>
            <circle cx={projectIso(12, 0, 80)[0]} cy={projectIso(12, 0, 80)[1]} r="3" className="fill-fg" />

            {/* Output socket on front-right face at Z = 56 (aligned with Portal 1 center) */}
            <circle
              cx={projectIso(38, 0, 56)[0]}
              cy={projectIso(38, 0, 56)[1]}
              r="3.2"
              fill="var(--color-surface)"
              className="text-fg"
              stroke="currentColor"
              strokeWidth="1.3"
            />
          </g>

          {/* 4. Input Conduit along +X passing straight through Portal 1 center (X = 38 -> 162, Y = 0, Z = 56) */}
          <g fill="none">
            <polyline
              points={isoPts([
                [38, 0, 56],
                [162, 0, 56],
              ])}
              className="text-border-strong"
              stroke="currentColor"
              strokeWidth="1.15"
              strokeDasharray="2 4"
            />
            <polyline
              points={isoPts([
                [38, 0, 56],
                [162, 0, 56],
              ])}
              className="pd-anim-stream-1 text-fg"
              stroke="currentColor"
              strokeWidth="1.85"
              strokeDasharray="12 32"
              strokeLinecap="round"
            />
          </g>

          {/* 5. Portal 1 (Evaluation Gate, X = 96) — Front Half (occludes incoming conduit) */}
          <IsometricPortal x={96} cy={0} cz={56} outerR={56} innerR={49} depth={6} layer="front" />

          {/* 6. Portal 2 (Runtime Isolation Ring, X = 282, tangent to floor at Z = 0) — Back Half */}
          <IsometricPortal x={282} cy={0} cz={56} outerR={56} innerR={49} depth={6} dashed layer="back" />

          {/* 7. Center 3D Isometric Evaluation Slab + Ground Pedestal (X = 162..218, Y = -32..32, Z = 50..62) */}
          <g>
            {/* Ground shadow */}
            <polygon
              points={isoPts([
                [165, -35, 0],
                [221, -35, 0],
                [221, 29, 0],
                [165, 29, 0],
              ])}
              fill="var(--color-fg)"
              fillOpacity="0.06"
            />

            {/* Support pedestal anchoring slab to Z = 0 */}
            <polygon
              points={isoPts([
                [182, -10, 0],
                [198, -10, 0],
                [198, 10, 0],
                [182, 10, 0],
              ])}
              fill="var(--color-surface-2)"
              className="text-border-strong"
              stroke="currentColor"
              strokeWidth="0.95"
            />
            <polyline
              points={isoPts([
                [190, 0, 0],
                [190, 0, 50],
              ])}
              fill="none"
              className="text-border-strong"
              stroke="currentColor"
              strokeWidth="1.15"
              strokeDasharray="2 2"
            />

            {/* Front-left face */}
            <polygon
              points={isoPts([
                [162, -32, 62],
                [218, -32, 62],
                [218, -32, 50],
                [162, -32, 50],
              ])}
              fill="var(--color-surface-2)"
            />

            {/* Front-right face */}
            <polygon
              points={isoPts([
                [218, -32, 62],
                [218, 32, 62],
                [218, 32, 50],
                [218, -32, 50],
              ])}
              fill="var(--color-surface)"
            />

            {/* Top face */}
            <polygon
              points={isoPts([
                [162, -32, 62],
                [218, -32, 62],
                [218, 32, 62],
                [162, 32, 62],
              ])}
              fill="url(#pd-card-fill)"
            />

            {/* Inner top ridge */}
            <polyline
              points={isoPts([
                [162, -32, 62],
                [218, -32, 62],
                [218, 32, 62],
              ])}
              fill="none"
              className="text-fg-2"
              stroke="currentColor"
              strokeWidth="1"
            />

            {/* Outer silhouette */}
            <polygon
              points={isoPts([
                [162, -32, 62],
                [162, 32, 62],
                [218, 32, 62],
                [218, 32, 50],
                [218, -32, 50],
                [162, -32, 50],
              ])}
              fill="none"
              className="text-fg"
              stroke="currentColor"
              strokeWidth="1.3"
              strokeLinejoin="round"
            />

            {/* Isometric contract schema lines on top face */}
            <polyline
              points={isoPts([
                [176, -18, 62],
                [176, 18, 62],
              ])}
              fill="none"
              className="text-fg"
              stroke="currentColor"
              strokeWidth="1.3"
              strokeLinecap="round"
            />
            <polyline
              points={isoPts([
                [190, -18, 62],
                [190, 10, 62],
              ])}
              fill="none"
              className="text-muted"
              stroke="currentColor"
              strokeWidth="1.15"
              strokeLinecap="round"
            />
            <polyline
              points={isoPts([
                [204, -18, 62],
                [204, 14, 62],
              ])}
              fill="none"
              className="text-muted"
              stroke="currentColor"
              strokeWidth="1.15"
              strokeLinecap="round"
            />
            <circle
              cx={projectIso(204, 21, 62)[0]}
              cy={projectIso(204, 21, 62)[1]}
              r="2.6"
              className="pd-anim-beacon fill-green"
            />
          </g>

          {/* 8. Three Branching Isometric Conduits passing cleanly inside Portal 2 aperture (X = 282, R_in = 49) */}
          <g fill="none">
            {[
              { yTarget: 64, animClass: "pd-anim-stream-1", width: "1.8", tone: "text-fg" },
              { yTarget: 0, animClass: "pd-anim-stream-2", width: "1.8", tone: "text-fg" },
              { yTarget: -64, animClass: "pd-anim-stream-3", width: "1.6", tone: "text-fg-2" },
            ].map(({ yTarget, animClass, width, tone }) => {
              const pts = isoPts([
                [218, yTarget * 0.18, 56],
                [282, yTarget * 0.4, 52],
                [318, yTarget, 14],
                [334, yTarget, 14],
              ]);
              return (
                <g key={yTarget}>
                  <polyline
                    points={pts}
                    className="text-border-strong"
                    stroke="currentColor"
                    strokeWidth="1.1"
                    strokeDasharray="2 4"
                    strokeLinejoin="round"
                  />
                  <polyline
                    points={pts}
                    className={`${animClass} ${tone}`}
                    stroke="currentColor"
                    strokeWidth={width}
                    strokeDasharray="12 32"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                  />
                </g>
              );
            })}
          </g>

          {/* 9. Portal 2 (Runtime Isolation Ring, X = 282) — Front Half */}
          <IsometricPortal x={282} cy={0} cz={56} outerR={56} innerR={49} depth={6} dashed layer="front" />

          {/* 10. Downstream 3D Isometric Service Stack (ordered back-to-front by depth) */}
          <g>
            {/* Internal lateral mesh bus connecting the 3 services along Y */}
            <polyline
              points={isoPts([
                [366, 64, 14],
                [366, -64, 14],
              ])}
              fill="none"
              className="text-border-strong"
              stroke="currentColor"
              strokeWidth="1.15"
              strokeDasharray="2 2"
            />

            <IsometricServiceNode x={366} y={64} port=":8080" primary />
            <IsometricServiceNode x={366} y={0} port=":8081" />
            <IsometricServiceNode x={366} y={-64} port=":8082" />
          </g>

          {/* 11. Directional Chevrons centered on the Y = 0 centerline on the Z = 0 isometric plane */}
          <g className="text-fg-2">
            {[
              { x0: 420, animClass: "pd-anim-chevron-1" },
              { x0: 444, animClass: "pd-anim-chevron-2" },
              { x0: 468, animClass: "pd-anim-chevron-3" },
            ].map(({ x0, animClass }) => (
              <polygon
                key={x0}
                points={isoPts([
                  [x0, -4, 0],
                  [x0 + 10, -4, 0],
                  [x0 + 10, -8.5, 0],
                  [x0 + 18, 0, 0],
                  [x0 + 10, 8.5, 0],
                  [x0 + 10, 4, 0],
                  [x0, 4, 0],
                ])}
                fill="none"
                stroke="currentColor"
                strokeWidth="1.15"
                strokeLinejoin="round"
                className={animClass}
              />
            ))}
          </g>
        </svg>
      </div>
    </div>
  );
}

function AuthPage() {
  const mode = serverMode();
  const copy = MODES[mode];
  const { light, toggle } = useTheme();
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [showPassword, setShowPassword] = useState(false);
  const [error, setError] = useState("");
  const [pending, setPending] = useState(false);
  const [offersRegister, setOffersRegister] = useState(false);

  useEffect(() => {
    let alive = true;
    fetch("/api/auth/mode", { credentials: "same-origin" })
      .then((response) => response.json() as Promise<ModeResponse>)
      .then((data) => {
        if (!alive) return;
        if (data.redirect) {
          window.location.assign(data.redirect);
        } else if (mode === "login" && data.mode === "setup") {
          window.location.assign("/auth/setup");
        } else if (mode === "setup" && data.mode === "login") {
          window.location.assign("/auth/login");
        } else if (mode === "login") {
          setOffersRegister(data.register === true);
        }
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [mode]);

  const next = new URLSearchParams(window.location.search).get("next") ?? "/";
  const endpoint = mode === "login" ? "/api/auth/login" : mode === "setup" ? "/api/auth/setup" : "/api/auth/register";

  async function submit(event: React.FormEvent) {
    event.preventDefault();
    if (pending) return;
    setError("");
    if (copy.confirm && password !== confirm) {
      setError("The two passwords do not match.");
      return;
    }
    setPending(true);
    try {
      const body: Record<string, string> = { username, password };
      if (copy.confirm) body.confirm = confirm;
      const data = await postAuth(endpoint, body);
      window.location.assign(data.redirect ?? next);
    } catch (e) {
      setError(e instanceof Error ? e.message : "Something went wrong. Try again.");
      setPending(false);
    }
  }

  return (
    <div className="relative grid min-h-screen bg-bg lg:grid-cols-[minmax(420px,38%)_1fr]">
      <ThemeToggle
        light={light}
        onToggle={toggle}
        className="absolute right-4 top-4 z-50 size-9 rounded-full border border-border bg-surface shadow-2xs sm:right-6 sm:top-6"
      />
      {/* Left Auth Column */}
      <main className="flex min-h-screen flex-col justify-between px-6 py-8 sm:px-10">
        {/* Top Brand Lockup */}
        <header className="flex items-center justify-center pt-1">
          <a href="/auth/login" className="inline-flex items-center gap-2.5 text-fg no-underline">
            <span
              className="grid size-7 place-items-center rounded-md bg-accent font-mono text-[13px] font-bold tracking-tight text-accent-fg shadow-2xs"
              aria-hidden="true"
            >
              p
            </span>
            <span className="text-[15px] font-semibold tracking-tight text-fg">platformd</span>
          </a>
        </header>

        {/* Centered Form */}
        <div className="mx-auto my-auto w-full max-w-[320px] py-10">
          <div className="mb-6 text-center">
            <h1 className="m-0 text-[21px] font-semibold tracking-tight text-fg">{copy.title}</h1>
            <p className="m-0 mt-1.5 text-[13px] text-muted">{copy.sub}</p>
          </div>

          {error ? (
            <div
              className="mb-4 flex items-start gap-2 rounded-lg border border-[color-mix(in_srgb,var(--color-red)_35%,var(--color-border))] bg-[color-mix(in_srgb,var(--color-red)_8%,transparent)] px-3.5 py-2.5 text-[12.5px] text-red"
              role="alert"
            >
              <AlertCircle className="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
              <span>{error}</span>
            </div>
          ) : null}

          <form method="post" action={endpoint} onSubmit={submit} className="flex flex-col gap-3.5">
            <div className="flex flex-col gap-1.5">
              <Label htmlFor="username" className="text-[12.5px] font-medium text-fg-2">
                Username
              </Label>
              <Input
                id="username"
                name="username"
                autoComplete="username"
                placeholder="Enter your username"
                required
                autoFocus
                value={username}
                onChange={(e) => setUsername(e.target.value)}
                className="h-9.5 rounded-lg bg-bg px-3 text-[13px]"
              />
              {copy.confirm ? (
                <p className="m-0 text-[11.5px] text-muted">3–32 characters: lowercase letters, digits, ., -, or _</p>
              ) : null}
            </div>

            <div className="flex flex-col gap-1.5">
              <Label htmlFor="password" className="text-[12.5px] font-medium text-fg-2">
                Password
              </Label>
              <div className="relative">
                <Input
                  id="password"
                  name="password"
                  type={showPassword ? "text" : "password"}
                  autoComplete={copy.autocomplete}
                  placeholder="••••••••"
                  required
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  className="h-9.5 rounded-lg bg-bg pl-3 pr-10 text-[13px]"
                />
                <button
                  type="button"
                  tabIndex={-1}
                  aria-label={showPassword ? "Hide password" : "Show password"}
                  onClick={() => setShowPassword((visible) => !visible)}
                  className="absolute right-2.5 top-1/2 grid size-6 -translate-y-1/2 cursor-pointer place-items-center rounded text-faint transition-colors hover:text-fg"
                >
                  {showPassword ? (
                    <EyeOff className="size-4" aria-hidden="true" />
                  ) : (
                    <Eye className="size-4" aria-hidden="true" />
                  )}
                </button>
              </div>
              {copy.confirm ? <p className="m-0 text-[11.5px] text-muted">At least 10 characters.</p> : null}
            </div>

            {copy.confirm ? (
              <div className="flex flex-col gap-1.5">
                <Label htmlFor="confirm" className="text-[12.5px] font-medium text-fg-2">
                  Confirm password
                </Label>
                <Input
                  id="confirm"
                  name="confirm"
                  type={showPassword ? "text" : "password"}
                  autoComplete="new-password"
                  placeholder="••••••••"
                  required
                  value={confirm}
                  onChange={(e) => setConfirm(e.target.value)}
                  className="h-9.5 rounded-lg bg-bg px-3 text-[13px]"
                />
              </div>
            ) : null}

            <Button
              className="mt-1.5 h-9.5 w-full gap-2 rounded-lg text-[13px] font-medium"
              variant="primary"
              type="submit"
              disabled={pending}
            >
              {pending ? <LoaderCircle className="size-4 motion-safe:animate-spin" aria-hidden="true" /> : null}
              <span>{copy.submit}</span>
              {!pending ? <ArrowRight className="size-3.5" aria-hidden="true" /> : null}
            </Button>
          </form>

          {mode === "login" && offersRegister ? (
            <p className="mt-5 text-center text-[12.5px] text-muted">
              Don&apos;t have an account?{" "}
              <a className="font-medium text-fg underline underline-offset-4 hover:text-fg-2" href="/auth/register">
                Create one
              </a>
            </p>
          ) : null}

          {mode === "register" ? (
            <p className="mt-5 text-center text-[12.5px] text-muted">
              Already have an account?{" "}
              <a className="font-medium text-fg underline underline-offset-4 hover:text-fg-2" href="/auth/login">
                Sign in
              </a>
            </p>
          ) : null}
        </div>

        {/* Bottom Console Footer */}
        <footer className="flex items-center justify-center gap-2 pb-1 text-[11.5px] text-muted">platformd</footer>
      </main>

      {/* Right Inset Illustration Panel */}
      <aside className="hidden p-3.5 lg:block" aria-hidden="true">
        <RuntimePipelineIllustration active={pending} />
      </aside>
    </div>
  );
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <AuthPage />
  </StrictMode>,
);
