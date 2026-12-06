import React, { useMemo } from "react";

interface SnowfallOverlayProps {
  active: boolean;
  variant: "hub" | "capsule";
  isVertical?: boolean;
  isLight?: boolean;
}

interface Flake {
  id: number;
  leftPct: number;
  sizePx: number;
  opacity: number;
  durationSec: number;
  delaySec: number;
  driftPx: number;
}

function seededUnit(seed: number): number {
  const x = Math.sin(seed * 12.9898 + 78.233) * 43758.5453;
  return x - Math.floor(x);
}

/**
 * Pure GPU CSS snowfall overlay (0 DOM nodes & ~0% CPU when hidden or disabled).
 */
export const SnowfallOverlay: React.FC<SnowfallOverlayProps> = ({
  active,
  variant,
  isVertical = false,
  isLight = false,
}) => {
  const count = variant === "hub" ? 34 : 18;
  const fallDist =
    variant === "hub" ? "520px" : isVertical ? "600px" : "120px";

  const flakes = useMemo<Flake[]>(() => {
    const out: Flake[] = [];
    for (let i = 0; i < count; i++) {
      const r1 = seededUnit(i + 1 + (variant === "hub" ? 100 : 300));
      const r2 = seededUnit(i + 37 + (variant === "hub" ? 200 : 500));
      const r3 = seededUnit(i + 91);
      const r4 = seededUnit(i + 157);
      const r5 = seededUnit(i + 211);

      const minSize = variant === "hub" ? 2.0 : 1.6;
      const maxSize = variant === "hub" ? 4.8 : 3.4;
      const minDur = variant === "hub" ? 6.0 : isVertical ? 6.5 : 3.8;
      const maxDur = variant === "hub" ? 13.0 : isVertical ? 12.0 : 7.5;
      const durationSec = minDur + r3 * (maxDur - minDur);

      out.push({
        id: i,
        leftPct: 2 + r1 * 96,
        sizePx: minSize + r2 * (maxSize - minSize),
        opacity: 0.35 + r4 * 0.53,
        durationSec,
        delaySec: -(r5 * durationSec),
        driftPx: (r4 > 0.5 ? 1 : -1) * (variant === "hub" ? 10 + r2 * 18 : 6 + r2 * 10),
      });
    }
    return out;
  }, [count, isVertical, variant]);

  if (!active) return null;

  return (
    <div
      aria-hidden="true"
      style={
        {
          "--snow-fall-dist": fallDist,
        } as React.CSSProperties
      }
      className={`pointer-events-none absolute inset-0 overflow-hidden ${
        variant === "capsule" ? "z-40 rounded-full" : "z-[15]"
      }`}
    >
      {flakes.map((f) => (
        <span
          key={f.id}
          className="snowflake-dot"
          style={
            {
              left: `${f.leftPct.toFixed(1)}%`,
              width: `${f.sizePx.toFixed(1)}px`,
              height: `${f.sizePx.toFixed(1)}px`,
              opacity: Number(f.opacity.toFixed(2)),
              backgroundColor: isLight
                ? "rgba(186, 230, 253, 0.95)"
                : "rgba(248, 250, 255, 0.95)",
              boxShadow: isLight
                ? "0 0 6px rgba(56, 189, 248, 0.55)"
                : "0 0 6px rgba(224, 242, 254, 0.75)",
              animationDuration: `${f.durationSec.toFixed(2)}s`,
              animationDelay: `${f.delaySec.toFixed(2)}s`,
              "--snow-drift": `${f.driftPx.toFixed(1)}px`,
            } as React.CSSProperties
          }
        />
      ))}
    </div>
  );
};
