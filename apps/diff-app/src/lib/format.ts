import type { AugmentRarity, GameMode, Role, Tier } from "../bindings";

export function fmtPct(value: number | null | undefined, digits = 1): string {
  if (value == null || Number.isNaN(value)) return "—";
  return `${value.toFixed(digits)}%`;
}

export function fmtDelta(value: number | null | undefined): string {
  if (value == null || Number.isNaN(value)) return "—";
  const sign = value > 0 ? "+" : "";
  return `${sign}${value.toFixed(1)}%`;
}

export function fmtInt(value: number): string {
  return value.toLocaleString("en-US");
}

export function champSplashUrl(championKey: string): string {
  return `https://ddragon.leagueoflegends.com/cdn/img/champion/splash/${championKey}_0.jpg`;
}

export function champLoadingUrl(championKey: string): string {
  return `https://ddragon.leagueoflegends.com/cdn/img/champion/loading/${championKey}_0.jpg`;
}

/** Calm, legible tier colors inspired by dpm.lol / Blitz (zero harsh neon). */
export function tierTextClass(tier: Tier): string {
  switch (tier) {
    case "S+":
      return "text-[#e6b968]";
    case "S":
      return "text-[#60a5fa]";
    case "A":
      return "text-[#4ade80]";
    case "B":
      return "text-[#a1a1aa]";
    case "C":
      return "text-[#d99166]";
    case "D":
      return "text-[#e57373]";
  }
}

export function tierBadgeClass(tier: Tier): string {
  switch (tier) {
    case "S+":
      return "bg-[#e6b968]/12 text-[#e6b968] border-[#e6b968]/30";
    case "S":
      return "bg-[#60a5fa]/12 text-[#60a5fa] border-[#60a5fa]/30";
    case "A":
      return "bg-[#4ade80]/10 text-[#4ade80] border-[#4ade80]/25";
    case "B":
      return "bg-white/[0.04] text-[#a1a1aa] border-white/[0.09]";
    case "C":
      return "bg-[#d99166]/10 text-[#d99166] border-[#d99166]/25";
    case "D":
      return "bg-[#e57373]/10 text-[#e57373] border-[#e57373]/25";
  }
}

export function tierAccentHex(tier: Tier): string {
  switch (tier) {
    case "S+":
      return "#e6b968";
    case "S":
      return "#60a5fa";
    case "A":
      return "#4ade80";
    case "B":
      return "#8e8e98";
    case "C":
      return "#d99166";
    case "D":
      return "#e57373";
  }
}

export function rarityBadgeClass(rarity: AugmentRarity): string {
  switch (rarity) {
    case "prismatic":
      return "bg-[#c084fc]/12 text-[#d8b4fe] border-[#c084fc]/25";
    case "gold":
      return "bg-[#e6b968]/12 text-[#e6b968] border-[#e6b968]/25";
    case "silver":
      return "bg-white/[0.05] text-[#b4b4be] border-white/[0.1]";
  }
}

export function modeLabel(mode: GameMode): string {
  switch (mode) {
    case "rankedSolo":
      return "Ranked Solo";
    case "aram":
      return "ARAM";
    case "aramMayhem":
      return "ARAM Mayhem";
    case "arena":
      return "Arena";
    case "normal":
      return "Normal";
  }
}

export function roleLabel(role: Role): string {
  switch (role) {
    case "top":
      return "Top";
    case "jungle":
      return "Jungle";
    case "mid":
      return "Mid";
    case "adc":
      return "ADC";
    case "support":
      return "Support";
  }
}

export function roleShort(role: Role): string {
  switch (role) {
    case "top":
      return "TOP";
    case "jungle":
      return "JGL";
    case "mid":
      return "MID";
    case "adc":
      return "ADC";
    case "support":
      return "SUP";
  }
}
