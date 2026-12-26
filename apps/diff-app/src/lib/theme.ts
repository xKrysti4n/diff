import type { ChampionSummary } from "../bindings";

export interface ChampionAccent {
  accent: string;
  soft: string;
  glow: string;
  secondary: string;
  ditherRgb: [number, number, number];
}

const PALETTES: Record<string, ChampionAccent> = {
  sky: {
    accent: "#60a5fa",
    soft: "rgba(96, 165, 250, 0.14)",
    glow: "rgba(96, 165, 250, 0.32)",
    secondary: "#a78bfa",
    ditherRgb: [147, 197, 253],
  },
  gold: {
    accent: "#e6b968",
    soft: "rgba(230, 185, 104, 0.14)",
    glow: "rgba(230, 185, 104, 0.32)",
    secondary: "#818cf8",
    ditherRgb: [243, 212, 152],
  },
  emerald: {
    accent: "#4ade80",
    soft: "rgba(74, 222, 128, 0.14)",
    glow: "rgba(74, 222, 128, 0.30)",
    secondary: "#38bdf8",
    ditherRgb: [134, 239, 172],
  },
  violet: {
    accent: "#a78bfa",
    soft: "rgba(167, 139, 250, 0.15)",
    glow: "rgba(167, 139, 250, 0.32)",
    secondary: "#60a5fa",
    ditherRgb: [196, 181, 253],
  },
  rose: {
    accent: "#fb7185",
    soft: "rgba(251, 113, 133, 0.14)",
    glow: "rgba(251, 113, 133, 0.32)",
    secondary: "#f6d78a",
    ditherRgb: [253, 164, 175],
  },
  amber: {
    accent: "#f59e0b",
    soft: "rgba(245, 158, 11, 0.14)",
    glow: "rgba(245, 158, 11, 0.30)",
    secondary: "#60a5fa",
    ditherRgb: [252, 211, 77],
  },
};

const KEY_OVERRIDES: Record<string, keyof typeof PALETTES> = {
  Ryze: "sky",
  Gwen: "sky",
  Jhin: "gold",
  Viego: "emerald",
  Amumu: "emerald",
  Thresh: "emerald",
  Ahri: "violet",
  Syndra: "violet",
  Viktor: "violet",
  Aatrox: "rose",
  Darius: "rose",
  Zed: "rose",
  Katarina: "rose",
  Yasuo: "sky",
  Yone: "rose",
  Ezreal: "gold",
  Lux: "gold",
  Leona: "amber",
  LeeSin: "amber",
  Riven: "emerald",
  Kalista: "emerald",
};

export function championAccentTheme(champ?: ChampionSummary): ChampionAccent {
  if (!champ) return PALETTES.sky;
  const override = KEY_OVERRIDES[champ.key];
  if (override) return PALETTES[override];

  const primaryTag = champ.tags[0];
  switch (primaryTag) {
    case "Mage":
      return PALETTES.violet;
    case "Assassin":
      return PALETTES.rose;
    case "Marksman":
      return PALETTES.gold;
    case "Support":
      return PALETTES.sky;
    case "Tank":
      return PALETTES.emerald;
    case "Fighter":
      return PALETTES.amber;
    default:
      return PALETTES.sky;
  }
}
