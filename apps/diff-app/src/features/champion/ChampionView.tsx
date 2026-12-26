import { useEffect, useMemo, useState } from "react";
import {
  ArrowLeft,
  Crown,
  Download,
  Search,
  Sparkles,
  Volume2,
  VolumeX,
  Wand2,
} from "lucide-react";
import {
  commands,
  type ChampionBuild_Serialize,
  type ChampionId,
  type GameMode,
  type ItemId,
  type Role,
  type SkillKey,
} from "../../bindings";
import { CommandPalette } from "../../components/CommandPalette";
import { DitherBackdrop } from "../../components/DitherBackdrop";
import { GameTooltip, useGameTooltip } from "../../components/GameTooltip";
import { RoleIcon } from "../../components/RoleIcon";
import { RuneMatrix } from "../../components/RuneMatrix";
import { SpotlightCard } from "../../components/SpotlightCard";
import { BuildAnalyticsSection } from "./BuildAnalyticsSection";
import type { CatalogIndex } from "../../lib/catalog";
import {
  champSplashUrl,
  fmtDelta,
  fmtInt,
  fmtPct,
  modeLabel,
  rarityBadgeClass,
  roleLabel,
} from "../../lib/format";
import {
  isUiSoundEnabled,
  playBuildSelect,
  playSyncSuccess,
  playUiTick,
  setUiSoundEnabled,
} from "../../lib/sound";
import { championAccentTheme } from "../../lib/theme";

interface ChampionViewProps {
  catalog: CatalogIndex;
  championId: ChampionId;
  mode: GameMode;
  role: Role | null;
  onModeChange: (mode: GameMode) => void;
  onSelectChampion: (id: ChampionId, role: Role | null) => void;
  onBack: () => void;
  onToast: (msg: string) => void;
}

type RailSortMode = "best" | "winRate" | "common";

interface BuildRailEntry {
  id: string;
  label: string;
  subtitle: string;
  badge: string;
  winRate: number | null;
  games: number;
  coreItems: ItemId[];
}

const EMERALD_CREST =
  "https://raw.communitydragon.org/latest/plugins/rcp-fe-lol-static-assets/global/default/images/ranked-mini-crests/emerald.svg";

const CDRAGON_STYLES =
  "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1/perk-images/styles";

const STYLE_ICON_MAP: Record<number, string> = {
  8000: `${CDRAGON_STYLES}/7201_precision.png`,
  8100: `${CDRAGON_STYLES}/7200_domination.png`,
  8200: `${CDRAGON_STYLES}/7202_sorcery.png`,
  8300: `${CDRAGON_STYLES}/7203_whimsy.png`,
  8400: `${CDRAGON_STYLES}/7204_resolve.png`,
};

const SKILL_ROWS: SkillKey[] = ["Q", "W", "E", "R"];

function computeMaxOrder(order: SkillKey[]): SkillKey[] {
  const counts: Record<"Q" | "W" | "E", number> = { Q: 0, W: 0, E: 0 };
  const finishedAt: Record<"Q" | "W" | "E", number> = { Q: 99, W: 99, E: 99 };
  order.forEach((k, idx) => {
    if (k === "Q" || k === "W" || k === "E") {
      counts[k] += 1;
      if (counts[k] === 5 && finishedAt[k] === 99) finishedAt[k] = idx;
    }
  });
  return (["Q", "W", "E"] as Array<"Q" | "W" | "E">).sort((a, b) => {
    if (finishedAt[a] !== finishedAt[b]) return finishedAt[a] - finishedAt[b];
    return counts[b] - counts[a];
  });
}

function fmtCompactGames(games: number): string {
  if (games <= 0) return "—";
  if (games >= 100_000) return `${(games / 1000).toFixed(0)}k`;
  if (games >= 1_000) return `${(games / 1000).toFixed(1)}k`;
  return fmtInt(games);
}

export function ChampionView({
  catalog,
  championId,
  mode,
  role,
  onModeChange,
  onSelectChampion,
  onBack,
  onToast,
}: ChampionViewProps) {
  const [build, setBuild] = useState<ChampionBuild_Serialize | null>(null);
  const [loading, setLoading] = useState(true);
  const [importing, setImporting] = useState(false);
  const [imported, setImported] = useState(false);
  const [importingSpells, setImportingSpells] = useState(false);
  const [spellsImported, setSpellsImported] = useState(false);
  const [switcherOpen, setSwitcherOpen] = useState(false);
  const [railSort, setRailSort] = useState<RailSortMode>("best");
  const [otpOnly, setOtpOnly] = useState(false);
  const [selectedEntryId, setSelectedEntryId] = useState<string>("core-0");
  const [soundOn, setSoundOn] = useState<boolean>(() => isUiSoundEnabled());

  const tooltip = useGameTooltip();
  const champ = catalog.champions.get(championId);
  const theme = useMemo(() => championAccentTheme(champ), [champ]);

  useEffect(() => {
    let active = true;
    setLoading(true);
    setImported(false);
    setSpellsImported(false);
    setSelectedEntryId("core-0");
    setOtpOnly(false);
    commands
      .getChampionBuild(championId, mode, role)
      .then((res) => {
        if (active) setBuild(res);
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [championId, mode, role]);

  const maxOrder = useMemo(
    () => (build ? computeMaxOrder(build.skillOrder) : (["Q", "W", "E"] as SkillKey[])),
    [build]
  );

  // Build Emerald+ entries for the Blitz-style vertical rail directly from analytics.coreSets
  const railEntries = useMemo<BuildRailEntry[]>(() => {
    if (!build) return [];
    const sets = [...build.analytics.coreSets];
    if (sets.length === 0) {
      return [
        {
          id: "core-0",
          label: "Recommended",
          subtitle: `${fmtInt(build.analytics.totalGames)} GAMES`,
          badge: "Best · Emerald+",
          winRate: build.winRate,
          games: build.analytics.totalGames,
          coreItems: build.items.core.slice(0, 3),
        },
      ];
    }

    const sorted = [...sets];
    if (railSort === "winRate") {
      const minGames = Math.max(15, (sets[0]?.games ?? 0) * 0.05);
      sorted.sort((a, b) => {
        const aQual = a.games >= minGames ? 1 : 0;
        const bQual = b.games >= minGames ? 1 : 0;
        if (aQual !== bQual) return bQual - aQual;
        return (b.winRate ?? 0) - (a.winRate ?? 0);
      });
    } else if (railSort === "common") {
      sorted.sort((a, b) => b.games - a.games);
    } else {
      // "best" balances winrate + popularity
      sorted.sort((a, b) => {
        const scoreA = (a.winRate ?? 50) + Math.log10(Math.max(10, a.games)) * 1.4;
        const scoreB = (b.winRate ?? 50) + Math.log10(Math.max(10, b.games)) * 1.4;
        return scoreB - scoreA;
      });
    }

    const picked: typeof sets = [];
    const seen = new Set<string>();
    for (const s of sorted) {
      const sig = s.items
        .slice(0, 2)
        .map((i) => i.itemId)
        .join("-");
      if (!seen.has(sig) && s.items.length > 0) {
        seen.add(sig);
        picked.push(s);
        if (picked.length >= 4) break;
      }
    }

    return picked.map((s, idx) => {
      const firstItem = catalog.items.get(s.items[0]?.itemId);
      const shortName = firstItem?.name
        ? firstItem.name.split(" ").slice(0, 2).join(" ")
        : `Core #${idx + 1}`;
      return {
        id: `core-${idx}`,
        label: shortName,
        subtitle: `${fmtInt(s.games)} GAMES`,
        badge:
          railSort === "winRate"
            ? "Highest WR · Emerald+"
            : railSort === "common"
            ? "Most Common · Emerald+"
            : idx === 0
            ? "Best · Emerald+"
            : "Alt · Emerald+",
        winRate: s.winRate,
        games: s.games,
        coreItems: s.items.map((i) => i.itemId).slice(0, 3),
      };
    });
  }, [build, catalog.items, railSort]);

  const activeEntry = useMemo(
    () => railEntries.find((e) => e.id === selectedEntryId) ?? railEntries[0] ?? null,
    [railEntries, selectedEntryId]
  );

  const { counters, favorable } = useMemo(() => {
    if (!build) return { counters: [], favorable: [] };
    const neg = build.matchups
      .filter((m) => (m.delta ?? 0) < 0)
      .sort((a, b) => (a.delta ?? 0) - (b.delta ?? 0));
    const pos = build.matchups
      .filter((m) => (m.delta ?? 0) >= 0)
      .sort((a, b) => (b.delta ?? 0) - (a.delta ?? 0));
    return { counters: neg, favorable: pos };
  }, [build]);

  const handleToggleSound = () => {
    const next = !soundOn;
    setSoundOn(next);
    setUiSoundEnabled(next);
    if (next) playUiTick();
  };

  const handleImportRunes = async () => {
    setImporting(true);
    try {
      const message = await commands.importChampionRunes(championId, mode, role);
      setImported(true);
      playSyncSuccess();
      onToast(message);
    } catch (err) {
      onToast(`Import failed: ${String(err)}`);
    } finally {
      setImporting(false);
    }
  };

  const handleImportSpells = async () => {
    setImportingSpells(true);
    try {
      const message = await commands.importChampionSpells(championId, mode, role);
      setSpellsImported(true);
      playSyncSuccess();
      onToast(message);
    } catch (err) {
      onToast(`Spell import failed: ${String(err)}`);
    } finally {
      setImportingSpells(false);
    }
  };

  if (!build) {
    return (
      <div className="flex h-full items-center justify-center bg-[#09090b] text-xs text-[#71717a]">
        Loading build...
      </div>
    );
  }

  const splashUrl = champ?.key ? champSplashUrl(champ.key) : null;
  const keystone = catalog.runes.get(build.runes.selectedPerkIds[0]);
  const subStyleIcon =
    STYLE_ICON_MAP[
      build.runes.subStyleId ||
        catalog.runes.get(build.runes.selectedPerkIds[4])?.styleId ||
        8400
    ];
  const displayWr = activeEntry?.winRate ?? build.winRate ?? 50;
  const totalGames = build.analytics.totalGames;

  // Assemble clean Core Path: Core 1 -> Boots -> Core 2 -> Core 3 -> Late
  const activeCorePath: ItemId[] = [];
  const coreItems = activeEntry?.coreItems.length ? activeEntry.coreItems : build.items.core;
  if (coreItems[0]) activeCorePath.push(coreItems[0]);
  if (build.items.boots[0]) activeCorePath.push(build.items.boots[0]);
  if (coreItems[1]) activeCorePath.push(coreItems[1]);
  if (coreItems[2]) activeCorePath.push(coreItems[2]);
  if (build.items.situational[0] && !activeCorePath.includes(build.items.situational[0])) {
    activeCorePath.push(build.items.situational[0]);
  }

  const hasAugments = mode === "aramMayhem" && build.augments.length > 0;
  const railTabIdx = (["best", "winRate", "common"] as RailSortMode[]).indexOf(railSort);

  return (
    <div className="relative h-full overflow-y-auto bg-[#09090b]">
      {/* Subtle global dither dot-matrix paper texture */}
      <div
        aria-hidden="true"
        className="dither-grain pointer-events-none fixed inset-0 z-0 opacity-45"
      />

      {/* Framed Bayer 4x4 Dithered Hero Stage (natural splash aspect, 1:1 square pixels) */}
      <div
        aria-hidden="true"
        className="pointer-events-none absolute inset-x-0 top-0 z-0 h-[250px] overflow-hidden"
      >
        <div className="relative mx-auto h-full max-w-[1260px]">
          <div
            className="absolute inset-y-0 right-0 w-full max-w-[760px]"
            style={{
              maskImage:
                "linear-gradient(90deg, transparent 0%, rgba(0,0,0,0.92) 22%, rgba(0,0,0,1) 76%, transparent 100%)",
              WebkitMaskImage:
                "linear-gradient(90deg, transparent 0%, rgba(0,0,0,0.92) 22%, rgba(0,0,0,1) 76%, transparent 100%)",
            }}
          >
            <DitherBackdrop
              imageUrl={splashUrl}
              tintRgb={theme.ditherRgb}
              pixelSize={2}
              opacity={0.62}
            />
          </div>
        </div>
        <div
          className="absolute inset-0"
          style={{
            background:
              "linear-gradient(180deg, rgba(9,9,11,0.08) 0%, rgba(9,9,11,0.32) 62%, #09090b 100%)",
          }}
        />
      </div>

      <div
        className={`relative z-10 mx-auto max-w-[1260px] pb-12 transition-opacity duration-150 ${
          loading ? "opacity-65" : "opacity-100"
        }`}
      >
        {/* 1. BAYER 4x4 DITHERED CINEMATIC HERO */}
        <header className="relative px-6 pb-6 pt-5">
          <div className="relative z-10 flex flex-col gap-6">
            {/* Top Utility Row */}
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="flex items-center gap-2">
                <button
                  onClick={() => {
                    playUiTick();
                    onBack();
                  }}
                  className="tactile-press inline-flex items-center gap-1.5 rounded-lg border border-white/[0.09] bg-[#0e0f14]/85 px-2.5 py-1 text-[11.5px] font-medium text-[#a1a1aa] backdrop-blur-md hover:border-white/[0.2] hover:text-white"
                >
                  <ArrowLeft className="h-3.5 w-3.5" />
                  Tier List
                </button>
                <button
                  onClick={() => {
                    playUiTick();
                    setSwitcherOpen(true);
                  }}
                  className="tactile-press inline-flex items-center gap-1.5 rounded-lg border border-white/[0.09] bg-[#0e0f14]/85 px-2.5 py-1 text-[11.5px] font-medium text-[#d4d4d8] backdrop-blur-md hover:border-white/[0.2] hover:text-white"
                >
                  <Search className="h-3 w-3 text-[#71717a]" />
                  Switch Champion
                </button>
              </div>

              <div className="flex flex-wrap items-center gap-2.5">
                <div className="inline-flex items-center rounded-lg border border-white/[0.09] bg-[#0e0f14]/85 p-0.5 backdrop-blur-md">
                  {(["rankedSolo", "aramMayhem", "aram"] as GameMode[]).map((m) => (
                    <button
                      key={m}
                      onClick={() => {
                        playUiTick();
                        onModeChange(m);
                      }}
                      className={`tactile-press rounded-md px-2.5 py-1 text-[11px] font-semibold ${
                        mode === m
                          ? "bg-[#f4f4f6] text-[#09090b]"
                          : "text-[#8b8f9e] hover:text-white"
                      }`}
                    >
                      {modeLabel(m)}
                    </button>
                  ))}
                </div>

                <div className="inline-flex items-center gap-2 rounded-lg border border-white/[0.08] bg-[#0e0f14]/85 px-2.5 py-1 text-[11px] text-[#a1a1aa]">
                  <img src={EMERALD_CREST} alt="" className="h-3.5 w-3.5" />
                  <span>Emerald+</span>
                  <span className="h-0.5 w-0.5 bg-[#52525b]" />
                  <span className="font-mono text-[#d4d4d8]">{build.patch}</span>
                </div>

                <button
                  type="button"
                  onClick={handleToggleSound}
                  title={soundOn ? "Mute UI micro-sounds" : "Enable UI micro-sounds"}
                  className="tactile-press flex h-7 w-7 items-center justify-center rounded-lg border border-white/[0.09] bg-[#0e0f14]/85 text-[#a1a1aa] hover:border-white/[0.2] hover:text-white"
                >
                  {soundOn ? (
                    <Volume2 className="h-3.5 w-3.5" />
                  ) : (
                    <VolumeX className="h-3.5 w-3.5 text-[#52525b]" />
                  )}
                </button>
              </div>
            </div>

            {/* Hero Main Row */}
            <div className="flex flex-wrap items-end justify-between gap-5">
              <div className="flex items-center gap-4">
                <div className="relative h-14 w-14 shrink-0">
                  <div className="dither-shadow absolute inset-[4px_-4px_-4px_4px] -z-10 rounded-xl" />
                  <div className="h-14 w-14 overflow-hidden rounded-xl border border-white/[0.22] bg-[#14151c] shadow-[0_12px_28px_rgba(0,0,0,0.7)]">
                    {champ?.iconUrl && (
                      <img
                        src={champ.iconUrl}
                        alt={champ.name}
                        className="h-full w-full scale-[1.08] object-cover"
                      />
                    )}
                  </div>
                  {build.role && (
                    <span
                      title={roleLabel(build.role)}
                      className="absolute -bottom-1.5 -right-1.5 flex h-5 w-5 items-center justify-center rounded-md border border-white/[0.2] bg-[#09090b] text-[#f4f4f6] shadow-md"
                    >
                      <RoleIcon role={build.role} className="h-3 w-3" />
                    </span>
                  )}
                </div>

                <div>
                  <h1 className="font-display text-[32px] font-bold leading-none tracking-[-0.035em] text-white">
                    {champ?.name ?? `Champion #${championId}`}
                  </h1>
                  <div className="mt-1.5 flex items-center gap-2 text-xs text-[#a1a1aa]">
                    <span>{build.role ? roleLabel(build.role) : modeLabel(mode)}</span>
                    <span className="text-[#52525b]">·</span>
                    <span>{champ?.title ?? `Patch ${build.patch}`}</span>
                  </div>
                </div>
              </div>

              <div className="flex flex-wrap items-center gap-5">
                <div className="flex items-baseline gap-5">
                  <div className="text-right">
                    <div
                      className="font-display font-mono text-[21px] font-semibold leading-none tracking-[-0.02em] tabular-nums"
                      style={{ color: displayWr >= 50 ? theme.accent : "#ef4444" }}
                    >
                      {fmtPct(displayWr)}
                    </div>
                    <div className="mt-1 text-[10px] text-[#71717a]">Win rate</div>
                  </div>

                  <div className="text-right">
                    <div className="font-display font-mono text-[21px] font-semibold leading-none tracking-[-0.02em] text-white tabular-nums">
                      {fmtCompactGames(totalGames)}
                    </div>
                    <div className="mt-1 text-[10px] text-[#71717a]">Matches</div>
                  </div>
                </div>

                <div className="flex items-center gap-2">
                  <button
                    onClick={handleImportRunes}
                    disabled={importing}
                    className={`tactile-press relative inline-flex h-8.5 items-center gap-1.5 overflow-hidden rounded-lg border px-3.5 text-xs font-semibold ${
                      imported
                        ? "cta-sweep border-[#4ade80] bg-[#4ade80] text-[#052e16]"
                        : "border-white/90 bg-[#f4f4f6] text-[#09090b] shadow-[0_8px_22px_rgba(0,0,0,0.45)] hover:-translate-y-0.5 hover:bg-white"
                    }`}
                  >
                    {imported ? (
                      <svg
                        viewBox="0 0 16 16"
                        fill="none"
                        className="h-3.5 w-3.5"
                        stroke="currentColor"
                        strokeWidth="2.2"
                        strokeLinecap="round"
                        strokeLinejoin="round"
                      >
                        <path className="animate-check-draw" d="M3 8.5l3.2 3.2L13 4.8" />
                      </svg>
                    ) : (
                      <Download className="h-3.5 w-3.5" />
                    )}
                    {importing
                      ? "Syncing..."
                      : imported
                      ? "Synced to LoL"
                      : "Sync Runes"}
                  </button>

                  <button
                    onClick={handleImportSpells}
                    disabled={importingSpells}
                    className={`tactile-press inline-flex h-8.5 items-center gap-1.5 rounded-lg border px-3 text-xs font-medium ${
                      spellsImported
                        ? "border-[#60a5fa]/50 bg-[#60a5fa]/15 text-[#93c5fd]"
                        : "border-white/[0.12] bg-[#0e0f14]/85 text-[#d4d4d8] hover:border-white/[0.25] hover:text-white"
                    }`}
                  >
                    <Wand2 className="h-3.5 w-3.5" />
                    {importingSpells
                      ? "Updating..."
                      : spellsImported
                      ? "Spells Set"
                      : "Spells"}
                  </button>
                </div>
              </div>
            </div>
          </div>
        </header>

        <div className="dither-rule" />

        {/* 2. BLITZ-STYLE BUILD RAIL + ACTIVE BUILD SHEET */}
        <section className="grid grid-cols-1 border-b border-white/[0.07] lg:grid-cols-[276px_1fr]">
          {/* LEFT RAIL: Best / Win Rate / Common + Crown + Emerald+ / OTP / Pro Builds */}
          <aside className="flex flex-col border-b border-white/[0.07] bg-[#0d0d11]/70 lg:border-b-0 lg:border-r">
            {/* Segmented Sort Bar with Sliding Pill */}
            <div className="flex items-center gap-1.5 border-b border-white/[0.06] px-2.5 py-2.5">
              <div className="relative grid flex-1 grid-cols-3 rounded-lg bg-white/[0.03] p-0.5">
                {!otpOnly && (
                  <div
                    aria-hidden="true"
                    className="pointer-events-none absolute bottom-0.5 left-0.5 top-0.5 w-[calc(33.333%-1.3px)] rounded-md bg-[#f4f4f6] transition-transform duration-200"
                    style={{
                      transform: `translateX(${railTabIdx * 100}%)`,
                      transitionTimingFunction: "cubic-bezier(0.22, 1, 0.36, 1)",
                    }}
                  />
                )}
                {(
                  [
                    { id: "best", label: "Best" },
                    { id: "winRate", label: "Win Rate" },
                    { id: "common", label: "Common" },
                  ] as Array<{ id: RailSortMode; label: string }>
                ).map((tab) => {
                  const active = railSort === tab.id && !otpOnly;
                  return (
                    <button
                      key={tab.id}
                      type="button"
                      onClick={() => {
                        playUiTick();
                        setRailSort(tab.id);
                        setOtpOnly(false);
                      }}
                      className={`relative z-10 h-7 rounded-md text-[11px] font-semibold transition-colors ${
                        active ? "text-[#09090b]" : "text-[#71717a] hover:text-[#e4e4e7]"
                      }`}
                    >
                      {tab.label}
                    </button>
                  );
                })}
              </div>

              <button
                type="button"
                onClick={() => {
                  playUiTick();
                  setOtpOnly((v) => !v);
                }}
                title="OTP & Pro Builds"
                className={`tactile-press flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border transition-colors ${
                  otpOnly
                    ? "border-[#facc15]/55 bg-[#facc15]/20 text-[#fde047]"
                    : "border-[#facc15]/25 bg-[#facc15]/8 text-[#facc15] hover:border-[#facc15]/45"
                }`}
              >
                <Crown className="h-3.5 w-3.5" />
              </button>
            </div>

            <div className="flex flex-col gap-0.5 py-2">
              {!otpOnly && (
                <>
                  <div className="flex items-center gap-1.5 px-3 pb-1 pt-1 text-[10.5px] font-semibold text-[#4ade80]">
                    <img src={EMERALD_CREST} alt="" className="h-3.5 w-3.5" />
                    <span>Emerald+ Builds</span>
                  </div>

                  {railEntries.map((entry) => {
                    const active = activeEntry?.id === entry.id;
                    return (
                      <button
                        key={entry.id}
                        type="button"
                        onClick={() => {
                          if (selectedEntryId !== entry.id) {
                            playBuildSelect();
                            setSelectedEntryId(entry.id);
                          }
                        }}
                        className="tactile-press group relative flex w-full items-center justify-between gap-2 px-3 py-2 text-left transition-colors hover:bg-white/[0.035]"
                        style={
                          active
                            ? {
                                backgroundImage: `radial-gradient(${theme.soft} 1px, transparent 1px), linear-gradient(90deg, ${theme.soft} 0%, transparent 100%)`,
                                backgroundSize: "4px 4px, 100% 100%",
                              }
                            : undefined
                        }
                      >
                        <span
                          className="absolute bottom-1 left-0 top-1 w-[2.5px] rounded-r transition-colors"
                          style={{
                            backgroundColor: active ? theme.accent : "transparent",
                          }}
                        />

                        <div className="min-w-0">
                          <div
                            className="truncate text-xs font-semibold transition-colors"
                            style={{ color: active ? theme.accent : "#f4f4f6" }}
                          >
                            {entry.label}
                          </div>
                          <div className="mt-0.5 truncate font-mono text-[9.5px] text-[#71717a]">
                            {entry.subtitle}
                          </div>
                        </div>

                        <div className="flex shrink-0 items-center gap-1">
                          {keystone?.iconUrl && (
                            <div className="relative mr-0.5 h-5 w-5">
                              <img
                                src={keystone.iconUrl}
                                alt={keystone.name}
                                className="h-5 w-5 object-contain"
                              />
                              {subStyleIcon && (
                                <img
                                  src={subStyleIcon}
                                  alt=""
                                  className="absolute -bottom-0.5 -right-0.5 h-2.5 w-2.5 rounded-full bg-[#09090b] p-[1px]"
                                />
                              )}
                            </div>
                          )}

                          {entry.coreItems.slice(0, 2).map((id) => {
                            const item = catalog.items.get(id);
                            return (
                              <div
                                key={id}
                                className="h-5 w-5 overflow-hidden rounded border border-white/[0.14] bg-[#14151c]"
                              >
                                {item?.iconUrl && (
                                  <img
                                    src={item.iconUrl}
                                    alt={item.name}
                                    className="h-full w-full object-cover"
                                  />
                                )}
                              </div>
                            );
                          })}

                          <span className="ml-0.5 rounded bg-white/[0.06] px-1.5 py-0.5 font-mono text-[10px] font-semibold text-[#d4d4d8] tabular-nums">
                            {entry.winRate != null ? `${Math.round(entry.winRate)}%` : "—"}
                          </span>
                        </div>
                      </button>
                    );
                  })}
                </>
              )}

              {/* OTP Builds Feed Placeholder (Ready for Riot KR/EUW OTP pipeline) */}
              <div className="mt-2 flex items-center gap-1.5 px-3 pb-1 pt-1.5 text-[10.5px] font-semibold text-[#facc15]">
                <Crown className="h-3 w-3" />
                <span>{champ?.name ?? "Champion"} OTP Builds</span>
              </div>
              <div className="mx-3 rounded-lg border border-dashed border-white/[0.08] bg-white/[0.015] px-3 py-2.5 text-[10.5px] leading-relaxed text-[#71717a]">
                KR / EUW Master+ One-Trick builds feed ready — connect Riot OTP scraper to
                populate live setups here.
              </div>

              {/* Pro Builds Feed Placeholder */}
              <div className="mt-2 flex items-center gap-1.5 px-3 pb-1 pt-1.5 text-[10.5px] font-semibold text-[#a1a1aa]">
                <span>Pro Builds</span>
              </div>
              <div className="mx-3 rounded-lg border border-dashed border-white/[0.08] bg-white/[0.015] px-3 py-2.5 text-[10.5px] leading-relaxed text-[#71717a]">
                Pro SoloQ &amp; Stage match history (with <span className="text-[#a1a1aa]">vs matchup</span>)
                will appear here automatically.
              </div>
            </div>
          </aside>

          {/* RIGHT WORKSPACE: Balanced 2-Column Active Build Sheet (Compact Runes | Core Path + Leveling) */}
          <div className="flex flex-col gap-4 px-6 py-4">
            <div className="flex flex-wrap items-center justify-between gap-2 border-b border-dashed border-white/[0.08] pb-2.5">
              <div className="flex items-center gap-2.5">
                <span className="text-sm font-semibold text-white">
                  {activeEntry?.label ?? "Recommended Core"}
                </span>
                <span
                  className="rounded px-2 py-0.5 text-[10px] font-semibold"
                  style={{
                    backgroundColor: theme.soft,
                    color: theme.accent,
                    border: `1px solid ${theme.accent}44`,
                  }}
                >
                  {activeEntry?.badge ?? "Emerald+"}
                </span>
              </div>
              <span className="font-mono text-[11px] text-[#71717a] tabular-nums">
                {activeEntry?.subtitle ?? `${fmtInt(totalGames)} GAMES`}
              </span>
            </div>

            <div className="grid grid-cols-1 items-start gap-6 xl:grid-cols-[auto_1fr]">
              {/* Left: Compact Runes (zero empty void between trees) */}
              <div
                key={`runes-${activeEntry?.id ?? "default"}`}
                className="animate-build-cascade xl:border-r xl:border-dashed xl:border-white/[0.08] xl:pr-6"
              >
                <div className="mb-3 flex items-center justify-between gap-4">
                  <span className="text-[10.5px] font-semibold uppercase tracking-[0.08em] text-[#a1a1aa]">
                    Runes
                  </span>
                  <span className="font-mono text-[10px] text-[#52525b]">
                    Hover for details
                  </span>
                </div>
                <RuneMatrix
                  runes={build.runes}
                  catalog={catalog}
                  onShowTooltip={tooltip.show}
                  onMoveTooltip={tooltip.move}
                  onHideTooltip={tooltip.hide}
                />
              </div>

              {/* Right: Core Path + Starter/Situational + 1-18 Leveling Matrix */}
              <div className="flex min-w-0 flex-col gap-5">
                <div>
                  <div className="mb-2.5 flex items-center justify-between">
                    <span className="text-[10.5px] font-semibold uppercase tracking-[0.08em] text-[#a1a1aa]">
                      Item Progression
                    </span>
                    <span className="font-mono text-[10.5px] text-[#52525b]">
                      Core · Patch {build.patch}
                    </span>
                  </div>

                  {/* Cascading Core Item Strip */}
                  <div
                    key={`core-${activeEntry?.id ?? "default"}`}
                    className="flex flex-wrap items-center gap-2"
                  >
                    {build.items.starter[0] && (
                      <>
                        {(() => {
                          const sId = build.items.starter[0];
                          const info = catalog.items.get(sId);
                          return (
                            <div
                              onMouseEnter={(e) =>
                                info &&
                                tooltip.show(e, {
                                  title: info.name,
                                  subtitle: "Starter",
                                  badge: info.gold > 0 ? `${info.gold}g` : undefined,
                                  description: info.plaintext || undefined,
                                  iconUrl: info.iconUrl,
                                })
                              }
                              onMouseMove={tooltip.move}
                              onMouseLeave={tooltip.hide}
                              className="tactile-press h-10 w-10 cursor-pointer overflow-hidden rounded-lg border border-white/[0.14] bg-[#14151c] opacity-85 hover:-translate-y-0.5 hover:border-white/[0.45] hover:opacity-100"
                            >
                              {info?.iconUrl && (
                                <img
                                  src={info.iconUrl}
                                  alt={info.name}
                                  className="h-full w-full object-cover"
                                />
                              )}
                            </div>
                          );
                        })()}
                        <span className="text-xs text-[#3f3f46]">→</span>
                      </>
                    )}

                    {activeCorePath.map((id, idx) => {
                      const info = catalog.items.get(id);
                      return (
                        <div
                          key={`${id}-${idx}`}
                          className="animate-build-cascade flex items-center gap-2"
                          style={{ animationDelay: `${idx * 32}ms` }}
                        >
                          {idx > 0 && <span className="text-xs text-[#3f3f46]">→</span>}
                          <div
                            onMouseEnter={(e) =>
                              info &&
                              tooltip.show(e, {
                                title: info.name,
                                badge: info.gold > 0 ? `${info.gold}g` : undefined,
                                description: info.plaintext || undefined,
                                iconUrl: info.iconUrl,
                              })
                            }
                            onMouseMove={tooltip.move}
                            onMouseLeave={tooltip.hide}
                            className="tactile-press h-10 w-10 cursor-pointer overflow-hidden rounded-lg border border-white/[0.18] bg-[#14151c] hover:-translate-y-0.5 hover:border-white/[0.5]"
                          >
                            {info?.iconUrl && (
                              <img
                                src={info.iconUrl}
                                alt={info.name}
                                className="h-full w-full object-cover"
                              />
                            )}
                          </div>
                        </div>
                      );
                    })}
                  </div>
                </div>

                {/* Clean Stippled 1-18 Skill Matrix */}
                <div className="border-t border-dashed border-white/[0.08] pt-4">
                  <div className="mb-2.5 flex items-center justify-between">
                    <span className="text-[10.5px] font-semibold uppercase tracking-[0.08em] text-[#a1a1aa]">
                      Skill Leveling
                    </span>
                    <span className="font-mono text-[11px] font-semibold text-[#e4e4e7]">
                      {maxOrder.join(" › ")}
                    </span>
                  </div>

                  <div className="overflow-x-auto">
                    <div
                      className="grid min-w-[400px] items-center gap-[3px] font-mono"
                      style={{ gridTemplateColumns: "16px repeat(18, minmax(0, 1fr))" }}
                    >
                      <div />
                      {Array.from({ length: 18 }, (_, i) => {
                        const lvl = i + 1;
                        const isUlt = lvl === 6 || lvl === 11 || lvl === 16;
                        return (
                          <div
                            key={lvl}
                            className={`text-center text-[9px] tabular-nums ${
                              isUlt ? "font-bold text-[#e4e4e7]" : "text-[#52525b]"
                            }`}
                          >
                            {lvl}
                          </div>
                        );
                      })}

                      {SKILL_ROWS.map((key) => (
                        <div key={key} className="contents">
                          <div className="text-[10px] font-semibold text-[#71717a]">{key}</div>
                          {Array.from({ length: 18 }, (_, i) => {
                            const on = build.skillOrder[i] === key;
                            const isR = key === "R";
                            return (
                              <div
                                key={i}
                                className={`flex h-[18px] items-center justify-center rounded-[3px] text-[9px] font-bold ${
                                  on
                                    ? isR
                                      ? "border border-[#facc15]/45 bg-[#facc15]/18 text-[#fde047]"
                                      : "border border-white/[0.16] bg-white/[0.14] text-white"
                                    : ""
                                }`}
                              >
                                {on ? (
                                  key
                                ) : (
                                  <span className="h-[2px] w-[2px] rounded-full bg-white/[0.13]" />
                                )}
                              </div>
                            );
                          })}
                        </div>
                      ))}
                    </div>
                  </div>
                </div>
              </div>
            </div>
          </div>
        </section>

        <div className="dither-rule" />

        {/* 3. FULL-WIDTH DPM.LOL DIVERSITY & ITEMS MATRIX */}
        <section className="px-6 py-6">
          <BuildAnalyticsSection
            analytics={build.analytics}
            catalog={catalog}
            champKey={champ?.key}
            patch={build.patch}
            skillOrder={build.skillOrder}
            fallbackSpells={build.summonerSpells}
            fallbackWinRate={build.winRate}
            accentColor={theme.accent}
            onShowTooltip={tooltip.show}
            onMoveTooltip={tooltip.move}
            onHideTooltip={tooltip.hide}
          />
        </section>

        {/* 4. ARAM MAYHEM AUGMENTS (when applicable) */}
        {hasAugments && (
          <>
            <div className="dither-rule" />
            <section className="px-6 py-6">
              <div className="mb-3 flex items-center gap-2 text-[11px] font-bold uppercase tracking-[0.1em] text-[#d4d4d8]">
                <Sparkles className="h-3.5 w-3.5 text-[#a78bfa]" />
                ARAM Mayhem Augments
              </div>
              <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-3">
                {build.augments.slice(0, 12).map((aug) => {
                  const augInfo = catalog.augments.get(aug.augmentId);
                  return (
                    <SpotlightCard
                      key={aug.augmentId}
                      className="surface-panel rounded-xl p-3"
                    >
                      <div className="flex items-start justify-between gap-2">
                        <span className="text-xs font-bold text-white">
                          {augInfo?.name ?? `Augment #${aug.augmentId}`}
                        </span>
                        <span
                          className={`shrink-0 rounded px-1.5 py-0.5 text-[9.5px] font-bold uppercase ${rarityBadgeClass(
                            aug.rarity
                          )}`}
                        >
                          {aug.rarity}
                        </span>
                      </div>
                      <div className="mt-1.5 flex items-center gap-3 font-mono text-[11px] tabular-nums">
                        <span className="font-bold text-[#60a5fa]">{fmtPct(aug.winRate)}</span>
                        <span className="text-[#71717a]">{fmtCompactGames(aug.games)} games</span>
                      </div>
                      {aug.synergyNote && (
                        <p className="mt-1.5 text-[11px] leading-snug text-[#a1a1aa]">
                          {aug.synergyNote}
                        </p>
                      )}
                    </SpotlightCard>
                  );
                })}
              </div>
            </section>
          </>
        )}

        {/* 5. MATCHUPS WITH DITHERED DELTA BARS */}
        {(counters.length > 0 || favorable.length > 0) && (
          <>
            <div className="dither-rule" />
            <section className="grid grid-cols-1 gap-8 px-6 py-6 md:grid-cols-2">
              {[
                { title: "Strong against", list: favorable.slice(0, 6), positive: true },
                { title: "Weak against", list: counters.slice(0, 6), positive: false },
              ].map((group) => (
                <div key={group.title}>
                  <div className="mb-2.5 flex items-baseline justify-between">
                    <span className="text-[11px] font-bold uppercase tracking-[0.08em] text-[#a1a1aa]">
                      {group.title}
                    </span>
                    <span className="text-[10.5px] text-[#52525b]">Delta</span>
                  </div>
                  <div className="divide-y divide-white/[0.045]">
                    {group.list.map((m) => {
                      const opp = catalog.champions.get(m.opponentId);
                      const pct = Math.min(100, Math.abs(m.delta ?? 0) * 18);
                      return (
                        <button
                          key={m.opponentId}
                          type="button"
                          onClick={() => {
                            playBuildSelect();
                            onSelectChampion(m.opponentId, build.role);
                          }}
                          className="tactile-press flex w-full items-center justify-between py-2 text-left transition-opacity hover:opacity-85"
                        >
                          <div className="flex items-center gap-2.5">
                            <div className="h-7 w-7 overflow-hidden rounded-md border border-white/[0.14] bg-[#14151c]">
                              {opp?.iconUrl && (
                                <img
                                  src={opp.iconUrl}
                                  alt={opp.name}
                                  className="h-full w-full scale-[1.08] object-cover"
                                />
                              )}
                            </div>
                            <span className="text-xs font-medium text-[#e4e4e7]">
                              {opp?.name ?? `#${m.opponentId}`}
                            </span>
                          </div>
                          <div className="flex items-center gap-3">
                            <div
                              className="h-1.5 w-12 overflow-hidden"
                              style={{
                                backgroundImage:
                                  "radial-gradient(rgba(255,255,255,0.12) 1px, transparent 1px)",
                                backgroundSize: "3px 3px",
                              }}
                            >
                              <div
                                className="h-full"
                                style={{
                                  width: `${pct}%`,
                                  backgroundImage: group.positive
                                    ? "radial-gradient(#4ade80 1.2px, transparent 1.2px)"
                                    : "radial-gradient(#f87171 1.2px, transparent 1.2px)",
                                  backgroundSize: "3px 3px",
                                }}
                              />
                            </div>
                            <span
                              className={`w-11 text-right font-mono text-xs font-semibold tabular-nums ${
                                group.positive ? "text-[#4ade80]" : "text-[#f87171]"
                              }`}
                            >
                              {fmtDelta(m.delta)}
                            </span>
                          </div>
                        </button>
                      );
                    })}
                  </div>
                </div>
              ))}
            </section>
          </>
        )}
      </div>

      <GameTooltip state={tooltip.state} />

      <CommandPalette
        open={switcherOpen}
        onClose={() => setSwitcherOpen(false)}
        catalog={catalog}
        onSelectChampion={(id) => {
          setSwitcherOpen(false);
          onSelectChampion(id, role);
        }}
      />
    </div>
  );
}
