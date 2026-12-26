import { useMemo } from "react";

interface FooterTicksProps {
  className?: string;
}

/**
 * Quiet, restrained Totalis-inspired micro-tick edge along the bottom of the window.
 * Warm muted amber/terracotta center tapering softly into muted slate-violet edges.
 */
export function FooterTicks({ className = "" }: FooterTicksProps) {
  const ticks = useMemo(() => {
    const cols = 136;
    const rows = 5;
    const height = 22;
    const cellW = 1000 / cols;
    const cellH = height / rows;
    const out: Array<{ x: number; y: number; fill: string; opacity: number }> = [];

    for (let c = 0; c < cols; c++) {
      const t = c / (cols - 1);
      // Soft harmonic peaks across the width (not uniform)
      const peak =
        Math.pow(Math.sin(t * Math.PI * 2.5 + 0.4), 2) * 0.55 +
        Math.pow(Math.cos(t * Math.PI * 5.2 - 0.6), 2) * 0.35 +
        0.1;
      const activeRows = Math.max(1, Math.round(peak * rows));

      // Muted slate-violet on outer edges, warm terracotta/amber toward the center
      const distCenter = Math.abs(t - 0.5) * 2;
      const fill =
        distCenter < 0.34
          ? "#c26d42"
          : distCenter < 0.62
          ? "#8b6478"
          : "#636298";

      for (let r = 0; r < activeRows; r++) {
        const y = height - (r + 1) * cellH + 1;
        const verticalFade = 1 - r / Math.max(1, activeRows);
        const edgeFade = Math.sin(t * Math.PI);
        const opacity = Number(
          Math.max(0.05, Math.min(0.45, verticalFade * 0.44 * (0.25 + 0.75 * edgeFade))).toFixed(3)
        );
        out.push({
          x: Number((c * cellW + cellW * 0.4).toFixed(1)),
          y: Number(y.toFixed(1)),
          fill,
          opacity,
        });
      }
    }
    return out;
  }, []);

  return (
    <svg
      viewBox="0 0 1000 22"
      preserveAspectRatio="none"
      aria-hidden="true"
      className={`pointer-events-none block h-[22px] w-full select-none ${className}`}
    >
      {ticks.map((t, i) => (
        <rect
          key={i}
          x={t.x}
          y={t.y}
          width="1.8"
          height="2.6"
          rx="0.5"
          fill={t.fill}
          fillOpacity={t.opacity}
        />
      ))}
    </svg>
  );
}
