import type { Tier } from "../bindings";

interface TierShieldProps {
  tier: Tier;
  size?: "sm" | "md" | "lg";
}

const TIER_PALETTE: Record<
  Tier,
  { fill: string; stroke: string; text: string }
> = {
  "S+": { fill: "#2e2412", stroke: "#e5b85c", text: "#f6d78a" },
  S: { fill: "#1f1b2e", stroke: "#a78bfa", text: "#d8c8ff" },
  A: { fill: "#12252a", stroke: "#5eead4", text: "#99f6e4" },
  B: { fill: "#1d1e24", stroke: "#71717a", text: "#d4d4d8" },
  C: { fill: "#281c16", stroke: "#d9895b", text: "#f0b48f" },
  D: { fill: "#2a1619", stroke: "#e06c75", text: "#f59ca3" },
};

const SIZE_MAP = {
  sm: { box: "h-7 w-7", text: "text-[10.5px]" },
  md: { box: "h-8 w-8", text: "text-[11.5px]" },
  lg: { box: "h-11 w-11", text: "text-[15px]" },
};

/**
 * Crisp geometric crest emblem for champion tiers (S+ / S / A / B / C / D),
 * replacing generic rounded Tailwind pills.
 */
export function TierShield({ tier, size = "md" }: TierShieldProps) {
  const c = TIER_PALETTE[tier];
  const s = SIZE_MAP[size];

  return (
    <div
      className={`relative inline-flex shrink-0 items-center justify-center select-none ${s.box}`}
    >
      <svg
        viewBox="0 0 36 40"
        className="h-full w-full drop-shadow-[0_2px_6px_rgba(0,0,0,0.4)]"
        aria-hidden="true"
      >
        <path
          d="M18 2L33 7.5V21.5C33 29.8 26.4 35.6 18 38.5C9.6 35.6 3 29.8 3 21.5V7.5L18 2Z"
          fill={c.fill}
          stroke={c.stroke}
          strokeWidth="2"
          strokeLinejoin="round"
        />
        <path
          d="M18 5.2L29.8 9.6V21.2C29.8 27.6 24.6 32.3 18 34.8C11.4 32.3 6.2 27.6 6.2 21.2V9.6L18 5.2Z"
          fill="none"
          stroke={c.stroke}
          strokeOpacity="0.22"
          strokeWidth="1"
        />
      </svg>
      <span
        className={`absolute font-mono font-bold tracking-tight ${s.text}`}
        style={{ color: c.text }}
      >
        {tier}
      </span>
    </div>
  );
}
