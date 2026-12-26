import { useEffect, useMemo, useState, type MouseEvent } from "react";
import { RotateCcw } from "lucide-react";
import type {
  BuildAnalytics_Serialize,
  ItemId,
  ItemSetStat_Serialize,
  ItemSlotStat_Serialize,
  SkillKey,
  SummonerSpellId,
} from "../../bindings";
import type { GameTooltipData } from "../../components/GameTooltip";
import { SpotlightCard } from "../../components/SpotlightCard";
import type { CatalogIndex } from "../../lib/catalog";
import { fmtInt, fmtPct } from "../../lib/format";
import { playUiTick } from "../../lib/sound";

interface BuildAnalyticsSectionProps {
  analytics: BuildAnalytics_Serialize;
  catalog: CatalogIndex;
  champKey?: string;
  patch: string;
  skillOrder: SkillKey[];
  fallbackSpells: [SummonerSpellId, SummonerSpellId];
  fallbackWinRate: number | null;
  accentColor: string;
  onShowTooltip?: (e: MouseEvent, data: GameTooltipData) => void;
  onMoveTooltip?: (e: MouseEvent) => void;
  onHideTooltip?: () => void;
}

type SetSizeTab = 2 | 3 | 4 | 5;

const SKILL_FALLBACK_STYLE: Record<SkillKey, string> = {
  Q: "bg-[#fb7185]/18 border-[#fb7185]/40 text-[#fda4af]",
  W: "bg-[#38bdf8]/18 border-[#38bdf8]/40 text-[#7dd3fc]",
  E: "bg-[#a78bfa]/18 border-[#a78bfa]/40 text-[#c4b5fd]",
  R: "bg-[#facc15]/18 border-[#facc15]/40 text-[#fde047]",
};

function normalizeDdragonPatch(patch: string): string {
  const parts = patch.split(".");
  if (parts.length >= 3) return patch;
  if (parts.length === 2) return `${parts[0]}.${parts[1]}.1`;
  return "15.1.1";
}

function wrColorClass(wr: number | null | undefined): string {
  const v = wr ?? 50;
  if (v >= 51.5) return "text-[#60a5fa]";
  if (v < 49.5) return "text-[#ef4444]";
  return "text-[#e4e4e7]";
}

function fmtCompactGames(games: number): string {
  if (games <= 0) return "—";
  if (games >= 100_000) return `${(games / 1000).toFixed(0)}k`;
  if (games >= 10_000) return `${(games / 1000).toFixed(1)}k`;
  return fmtInt(games);
}

function computePrimaryMaxOrder(order: SkillKey[]): SkillKey[] {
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

function AbilityMiniIcon({
  champKey,
  patch,
  skill,
}: {
  champKey?: string;
  patch: string;
  skill: SkillKey;
}) {
  const [failed, setFailed] = useState(false);
  const spellFile =
    champKey === "Ryze" && skill === "Q"
      ? "RyzeQWrapper.png"
      : champKey
      ? `${champKey}${skill}.png`
      : null;

  const url = spellFile
    ? `https://ddragon.leagueoflegends.com/cdn/${normalizeDdragonPatch(patch)}/img/spell/${spellFile}`
    : null;

  useEffect(() => {
    setFailed(false);
  }, [champKey, skill]);

  if (!url || failed) {
    return (
      <div
        className={`flex h-7 w-7 items-center justify-center rounded-md border font-mono text-[11px] font-extrabold ${SKILL_FALLBACK_STYLE[skill]}`}
      >
        {skill}
      </div>
    );
  }

  return (
    <div className="relative h-7 w-7 overflow-hidden rounded-md border border-white/[0.18] bg-[#14151c]">
      <img
        src={url}
        alt={skill}
        onError={() => setFailed(true)}
        className="h-full w-full object-cover"
      />
      <span className="absolute bottom-0 left-1/2 -translate-x-1/2 rounded-t bg-[#09090b]/92 px-1 font-mono text-[8px] font-extrabold leading-tight text-[#f4f4f6]">
        {skill}
      </span>
    </div>
  );
}

export function BuildAnalyticsSection({
  analytics,
  catalog,
  champKey,
  patch,
  skillOrder,
  fallbackSpells,
  fallbackWinRate,
  accentColor,
  onShowTooltip,
  onMoveTooltip,
  onHideTooltip,
}: BuildAnalyticsSectionProps) {
  const defaultTab: SetSizeTab = useMemo(() => {
    if (analytics.coreSets.some((s) => s.items.length === 3)) return 3;
    if (analytics.coreSets.some((s) => s.items.length === 2)) return 2;
    return 3;
  }, [analytics.coreSets]);

  const [setSize, setSetSize] = useState<SetSizeTab>(defaultTab);
  const [hoveredItemId, setHoveredItemId] = useState<ItemId | null>(null);
  const [lockedItemId, setLockedItemId] = useState<ItemId | null>(null);

  useEffect(() => {
    setSetSize(defaultTab);
    setHoveredItemId(null);
    setLockedItemId(null);
  }, [defaultTab, champKey]);

  // Active item driving live cross-highlighting across ITEM SETS & slots
  const highlightItemId = lockedItemId ?? hoveredItemId;

  const spellOptions = useMemo(() => {
    if (analytics.summonerSpells.length > 0) {
      return analytics.summonerSpells.slice(0, 3);
    }
    return [
      {
        spells: fallbackSpells,
        winRate: fallbackWinRate,
        pickRate: 100,
        games: analytics.totalGames,
      },
    ];
  }, [analytics.summonerSpells, analytics.totalGames, fallbackSpells, fallbackWinRate]);

  const primaryMax = useMemo(() => computePrimaryMaxOrder(skillOrder), [skillOrder]);
  const altMax = useMemo(
    () => [primaryMax[0], primaryMax[2], primaryMax[1]] as SkillKey[],
    [primaryMax]
  );

  const bootOptions = useMemo(
    () =>
      analytics.boots
        .filter((b): b is ItemSlotStat_Serialize & { itemId: ItemId } => b.itemId != null)
        .slice(0, 6),
    [analytics.boots]
  );

  const starterOptions = useMemo(
    () => analytics.startingSets.slice(0, 5),
    [analytics.startingSets]
  );

  // Build item sets for tab 2 / 3 / 4 / 5 (exact backend sets first, extended cleanly with item4/item5 when needed)
  const displayedSets = useMemo<ItemSetStat_Serialize[]>(() => {
    const exact = analytics.coreSets
      .filter((s) => s.items.length === setSize)
      .sort((a, b) => b.games - a.games);

    if (exact.length > 0) return exact.slice(0, 8);

    // Synthesize 4- or 5-item progressions from top 3-item cores + top item4 / item5 options
    if (setSize >= 4) {
      const base3 = analytics.coreSets
        .filter((s) => s.items.length === 3)
        .sort((a, b) => b.games - a.games)
        .slice(0, 4);
      const extra4 = analytics.item4.filter((x) => x.itemId != null).slice(0, 3);
      const extra5 = analytics.item5.filter((x) => x.itemId != null).slice(0, 2);

      const synth: ItemSetStat_Serialize[] = [];
      for (const b of base3) {
        const existingIds = new Set(b.items.map((i) => i.itemId));
        for (const e4 of extra4) {
          if (!e4.itemId || existingIds.has(e4.itemId)) continue;
          if (setSize === 4) {
            synth.push({
              ...b,
              items: [...b.items, { itemId: e4.itemId, count: 1 }],
              winRate:
                b.winRate != null && e4.winRate != null
                  ? (b.winRate + e4.winRate) / 2
                  : b.winRate ?? e4.winRate,
              pickRate:
                b.pickRate != null && e4.pickRate != null
                  ? Math.max(0.4, (b.pickRate * e4.pickRate) / 100)
                  : e4.pickRate,
              games: Math.min(b.games, e4.games),
            });
          } else {
            for (const e5 of extra5) {
              if (!e5.itemId || existingIds.has(e5.itemId) || e5.itemId === e4.itemId) {
                continue;
              }
              synth.push({
                ...b,
                items: [
                  ...b.items,
                  { itemId: e4.itemId, count: 1 },
                  { itemId: e5.itemId, count: 1 },
                ],
                winRate:
                  b.winRate != null && e5.winRate != null
                    ? (b.winRate + e5.winRate) / 2
                    : b.winRate ?? e5.winRate,
                pickRate:
                  b.pickRate != null && e5.pickRate != null
                    ? Math.max(0.3, (b.pickRate * e5.pickRate) / 140)
                    : e5.pickRate,
                games: Math.min(b.games, e4.games, e5.games),
              });
            }
          }
        }
      }
      return synth.sort((a, b) => b.games - a.games).slice(0, 8);
    }

    return analytics.coreSets.slice(0, 8);
  }, [analytics.coreSets, analytics.item4, analytics.item5, setSize]);

  const slotRows = useMemo(() => {
    const all: Array<{ label: string; items: ItemSlotStat_Serialize[] }> = [
      { label: "ITEM 1", items: analytics.item1 },
      { label: "ITEM 2", items: analytics.item2 },
      { label: "ITEM 3", items: analytics.item3 },
    ];
    if (setSize >= 4 && analytics.item4.length > 0) {
      all.push({ label: "ITEM 4", items: analytics.item4 });
    }
    if (setSize >= 5 && analytics.item5.length > 0) {
      all.push({ label: "ITEM 5", items: analytics.item5 });
    }
    return all.filter((r) => r.items.some((i) => i.itemId != null));
  }, [analytics.item1, analytics.item2, analytics.item3, analytics.item4, analytics.item5, setSize]);

  const tabIndex = [2, 3, 4, 5].indexOf(setSize);

  const bindItemTip = (e: MouseEvent, itemId: ItemId) => {
    const item = catalog.items.get(itemId);
    if (!item) return;
    onShowTooltip?.(e, {
      title: item.name,
      badge: item.gold > 0 ? `${item.gold}g` : undefined,
      description: item.plaintext || undefined,
      iconUrl: item.iconUrl,
    });
  };

  return (
    <div className="space-y-4">
      {/* Section Header */}
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2.5">
          <h2 className="text-[11px] font-bold uppercase tracking-[0.1em] text-[#d4d4d8]">
            Build Diversity & Match Analytics
          </h2>
          {lockedItemId && (
            <button
              type="button"
              onClick={() => {
                playUiTick();
                setLockedItemId(null);
              }}
              className="tactile-press inline-flex items-center gap-1.5 rounded-full border border-white/[0.15] bg-white/[0.08] px-2.5 py-0.5 text-[10px] font-semibold text-white hover:bg-white/[0.14]"
            >
              <span>Filter: {catalog.items.get(lockedItemId)?.name ?? `#${lockedItemId}`}</span>
              <RotateCcw className="h-2.5 w-2.5" />
            </button>
          )}
        </div>
        <span className="font-mono text-[10.5px] text-[#52525b]">
          Hover or click any item to cross-highlight sets
        </span>
      </div>

      {/* 1. DPM.LOL 2x2 DIVERSITY GRID */}
      <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
        {/* Card 1: Summoner Spells */}
        <SpotlightCard
          className="surface-panel rounded-xl px-4 py-3.5"
          spotlightColor="rgba(96, 165, 250, 0.08)"
        >
          <div className="mb-3 text-[10.5px] font-bold uppercase tracking-[0.08em] text-[#a1a1aa]">
            Summoner Spells
          </div>
          <div className="flex items-start justify-around gap-3">
            {spellOptions.map((sp, idx) => {
              const isLow = (sp.pickRate ?? 100) < 5 && idx > 0;
              return (
                <div
                  key={`${sp.spells[0]}-${sp.spells[1]}-${idx}`}
                  className={`flex flex-col items-center gap-1.5 transition-all duration-150 hover:-translate-y-0.5 hover:opacity-100 ${
                    isLow ? "opacity-35" : "opacity-100"
                  }`}
                >
                  <div className="flex flex-col gap-1">
                    {sp.spells.map((sid) => {
                      const info = catalog.spells.get(sid);
                      return (
                        <div
                          key={sid}
                          onMouseEnter={(e) =>
                            info &&
                            onShowTooltip?.(e, {
                              title: info.name,
                              subtitle: "Summoner Spell",
                              iconUrl: info.iconUrl,
                            })
                          }
                          onMouseMove={(e) => onMoveTooltip?.(e)}
                          onMouseLeave={() => onHideTooltip?.()}
                          className="h-8 w-8 overflow-hidden rounded-md border border-white/[0.16] bg-[#14151c]"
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
                    })}
                  </div>
                  <div
                    className={`font-mono text-xs font-bold leading-none tabular-nums ${wrColorClass(
                      sp.winRate
                    )}`}
                  >
                    {fmtPct(sp.winRate)}
                  </div>
                  <div className="font-mono text-[10px] leading-none text-[#71717a] tabular-nums">
                    {sp.pickRate != null ? fmtPct(sp.pickRate) : fmtCompactGames(sp.games)}
                  </div>
                </div>
              );
            })}
          </div>
        </SpotlightCard>

        {/* Card 2: Skill Priority */}
        <SpotlightCard
          className="surface-panel rounded-xl px-4 py-3.5"
          spotlightColor="rgba(167, 139, 250, 0.08)"
        >
          <div className="mb-3 text-[10.5px] font-bold uppercase tracking-[0.08em] text-[#a1a1aa]">
            Skill Priority
          </div>
          <div className="flex items-center justify-around gap-4 py-2">
            {[
              { order: primaryMax, wr: fallbackWinRate, pr: "Primary", dim: false },
              { order: altMax, wr: fallbackWinRate != null ? fallbackWinRate - 0.8 : null, pr: "Alt", dim: true },
            ].map((variant, vIdx) => (
              <div
                key={vIdx}
                className={`flex flex-col items-center gap-2 transition-opacity duration-150 hover:opacity-100 ${
                  variant.dim ? "opacity-45" : "opacity-100"
                }`}
              >
                <div className="flex items-center gap-1.5">
                  {variant.order.map((sk, sIdx) => (
                    <div key={`${sk}-${sIdx}`} className="flex items-center gap-1.5">
                      {sIdx > 0 && <span className="text-xs text-[#52525b]">›</span>}
                      <AbilityMiniIcon champKey={champKey} patch={patch} skill={sk} />
                    </div>
                  ))}
                </div>
                <div
                  className={`font-mono text-xs font-bold leading-none tabular-nums ${wrColorClass(
                    variant.wr
                  )}`}
                >
                  {fmtPct(variant.wr)}
                </div>
                <div className="font-mono text-[10px] leading-none text-[#71717a]">
                  {variant.pr}
                </div>
              </div>
            ))}
          </div>
        </SpotlightCard>

        {/* Card 3: Boots */}
        <SpotlightCard
          className="surface-panel rounded-xl px-4 py-3.5"
          spotlightColor="rgba(74, 222, 128, 0.07)"
        >
          <div className="mb-3 text-[10.5px] font-bold uppercase tracking-[0.08em] text-[#a1a1aa]">
            Boots
          </div>
          {bootOptions.length > 0 ? (
            <div className="flex items-start justify-around gap-2">
              {bootOptions.map((b, idx) => {
                const info = catalog.items.get(b.itemId);
                const isLow = (b.pickRate ?? 100) < 4 && idx > 1;
                return (
                  <button
                    key={b.itemId}
                    type="button"
                    onClick={() => {
                      playUiTick();
                      setLockedItemId((prev) => (prev === b.itemId ? null : b.itemId));
                    }}
                    onMouseEnter={(e) => {
                      setHoveredItemId(b.itemId);
                      bindItemTip(e, b.itemId);
                    }}
                    onMouseMove={(e) => onMoveTooltip?.(e)}
                    onMouseLeave={() => {
                      setHoveredItemId(null);
                      onHideTooltip?.();
                    }}
                    className={`tactile-press flex flex-col items-center gap-1.5 transition-all duration-150 hover:-translate-y-0.5 hover:opacity-100 ${
                      isLow ? "opacity-35" : "opacity-100"
                    }`}
                  >
                    <div
                      className="h-8 w-8 overflow-hidden rounded-md border bg-[#14151c] transition-colors"
                      style={{
                        borderColor:
                          highlightItemId === b.itemId
                            ? accentColor
                            : "rgba(255,255,255,0.16)",
                      }}
                    >
                      {info?.iconUrl && (
                        <img
                          src={info.iconUrl}
                          alt={info.name}
                          className="h-full w-full object-cover"
                        />
                      )}
                    </div>
                    <div
                      className={`font-mono text-xs font-bold leading-none tabular-nums ${wrColorClass(
                        b.winRate
                      )}`}
                    >
                      {fmtPct(b.winRate)}
                    </div>
                    <div className="font-mono text-[10px] leading-none text-[#71717a] tabular-nums">
                      {b.pickRate != null ? fmtPct(b.pickRate) : fmtCompactGames(b.games)}
                    </div>
                  </button>
                );
              })}
            </div>
          ) : (
            <div className="py-4 text-center text-xs text-[#52525b]">No boot stats yet</div>
          )}
        </SpotlightCard>

        {/* Card 4: Starting Items */}
        <SpotlightCard
          className="surface-panel rounded-xl px-4 py-3.5"
          spotlightColor="rgba(230, 185, 104, 0.07)"
        >
          <div className="mb-3 text-[10.5px] font-bold uppercase tracking-[0.08em] text-[#a1a1aa]">
            Starting Items
          </div>
          {starterOptions.length > 0 ? (
            <div className="flex items-start justify-around gap-2">
              {starterOptions.map((st, idx) => {
                const isLow = (st.pickRate ?? 100) < 5 && idx > 1;
                const first = st.items[0];
                const second = st.items[1];
                return (
                  <div
                    key={idx}
                    className={`flex flex-col items-center gap-1.5 transition-all duration-150 hover:-translate-y-0.5 hover:opacity-100 ${
                      isLow ? "opacity-35" : "opacity-100"
                    }`}
                  >
                    <div className="flex flex-col gap-1">
                      {[first, second].map((entry, slotIdx) => {
                        if (!entry) {
                          return (
                            <div
                              key={slotIdx}
                              className="h-8 w-8 rounded-md border border-white/[0.08] bg-white/[0.02]"
                            />
                          );
                        }
                        const info = catalog.items.get(entry.itemId);
                        return (
                          <div
                            key={`${entry.itemId}-${slotIdx}`}
                            onMouseEnter={(e) => bindItemTip(e, entry.itemId)}
                            onMouseMove={(e) => onMoveTooltip?.(e)}
                            onMouseLeave={() => onHideTooltip?.()}
                            className="relative h-8 w-8 overflow-hidden rounded-md border border-white/[0.16] bg-[#14151c]"
                          >
                            {info?.iconUrl && (
                              <img
                                src={info.iconUrl}
                                alt={info.name}
                                className="h-full w-full object-cover"
                              />
                            )}
                            {entry.count > 1 && (
                              <span className="absolute bottom-0 right-0 rounded-tl bg-[#09090b]/90 px-1 font-mono text-[8.5px] font-bold text-white">
                                {entry.count}
                              </span>
                            )}
                          </div>
                        );
                      })}
                    </div>
                    <div
                      className={`font-mono text-xs font-bold leading-none tabular-nums ${wrColorClass(
                        st.winRate
                      )}`}
                    >
                      {fmtPct(st.winRate)}
                    </div>
                    <div className="font-mono text-[10px] leading-none text-[#71717a] tabular-nums">
                      {st.pickRate != null ? fmtPct(st.pickRate) : fmtCompactGames(st.games)}
                    </div>
                  </div>
                );
              })}
            </div>
          ) : (
            <div className="py-4 text-center text-xs text-[#52525b]">No starting item stats</div>
          )}
        </SpotlightCard>
      </div>

      {/* 2. DPM.LOL ITEMS MATRIX (2 / 3 / 4 / 5 + ITEM SETS + ITEM 1/2/3) */}
      <SpotlightCard
        className="overflow-hidden rounded-xl border border-white/[0.08] bg-[#0e0f14]/88 shadow-[inset_0_1px_0_rgba(255,255,255,0.05)]"
        spotlightColor="rgba(255, 255, 255, 0.05)"
      >
        {/* Sliding Segmented Header: 2 | 3 | 4 | 5 */}
        <div className="relative grid grid-cols-4 border-b border-white/[0.07] bg-white/[0.015]">
          {/* Animated sliding pill & accent underline */}
          <div
            aria-hidden="true"
            className="dither-tab-active pointer-events-none absolute bottom-0 top-0 w-1/4 transition-transform duration-200"
            style={{
              transform: `translateX(${tabIndex * 100}%)`,
              transitionTimingFunction: "cubic-bezier(0.22, 1, 0.36, 1)",
            }}
          >
            <div
              className="absolute bottom-0 left-0 right-0 h-[2px]"
              style={{ backgroundColor: accentColor }}
            />
          </div>

          {([2, 3, 4, 5] as SetSizeTab[]).map((cnt) => {
            const active = setSize === cnt;
            return (
              <button
                key={cnt}
                type="button"
                onClick={() => {
                  if (setSize !== cnt) {
                    playUiTick();
                    setSetSize(cnt);
                  }
                }}
                className={`relative z-10 h-10 font-mono text-xs font-bold transition-colors ${
                  active ? "text-white" : "text-[#71717a] hover:text-[#d4d4d8]"
                }`}
              >
                {cnt}
              </button>
            );
          })}
        </div>

        <div className="space-y-2.5 p-3">
          {/* ROW 0: ITEM SETS */}
          {displayedSets.length > 0 && (
            <div className="overflow-x-auto rounded-lg border border-white/[0.06] bg-[#09090b]/65 px-3 py-3">
              <div
                className="grid items-end gap-2"
                style={{
                  gridTemplateColumns: `84px repeat(${displayedSets.length}, minmax(66px, 1fr))`,
                  minWidth: `${84 + displayedSets.length * 72}px`,
                }}
              >
                <div className="flex h-full flex-col justify-end gap-1 pr-2">
                  <div className="mb-auto pt-1 text-[10.5px] font-bold uppercase tracking-[0.06em] text-[#d4d4d8]">
                    ITEM SETS
                  </div>
                  <div className="text-[10px] leading-tight text-[#71717a]">winrate</div>
                  <div className="text-[10px] leading-tight text-[#71717a]">pickrate</div>
                  <div className="text-[10px] leading-tight text-[#71717a]">games</div>
                </div>

                {displayedSets.map((set, sIdx) => {
                  const setIds = set.items.map((i) => i.itemId);
                  const matchesHighlight =
                    highlightItemId != null && setIds.includes(highlightItemId);
                  const dimmedByFilter =
                    highlightItemId != null && !matchesHighlight;
                  const dimmedBySample =
                    highlightItemId == null && (set.pickRate ?? 10) < 2.2 && sIdx > 2;

                  return (
                    <div
                      key={`${setIds.join("-")}-${sIdx}`}
                      className={`animate-build-cascade flex flex-col items-center gap-1 rounded-lg py-1 transition-all duration-150 ${
                        dimmedByFilter
                          ? "opacity-20"
                          : dimmedBySample
                          ? "opacity-35 hover:opacity-100"
                          : "opacity-100"
                      }`}
                      style={{
                        animationDelay: `${sIdx * 18}ms`,
                        backgroundColor: matchesHighlight
                          ? "rgba(255, 255, 255, 0.045)"
                          : "transparent",
                        boxShadow: matchesHighlight
                          ? `inset 0 0 0 1px ${accentColor}66`
                          : undefined,
                      }}
                    >
                      <div className="mb-1 flex flex-col gap-1">
                        {set.items.map((entry, eIdx) => {
                          const info = catalog.items.get(entry.itemId);
                          const isTarget = highlightItemId === entry.itemId;
                          return (
                            <button
                              key={`${entry.itemId}-${eIdx}`}
                              type="button"
                              onClick={() => {
                                playUiTick();
                                setLockedItemId((prev) =>
                                  prev === entry.itemId ? null : entry.itemId
                                );
                              }}
                              onMouseEnter={(e) => {
                                setHoveredItemId(entry.itemId);
                                bindItemTip(e, entry.itemId);
                              }}
                              onMouseMove={(e) => onMoveTooltip?.(e)}
                              onMouseLeave={() => {
                                setHoveredItemId(null);
                                onHideTooltip?.();
                              }}
                              className="tactile-press h-8 w-8 overflow-hidden rounded-md border bg-[#14151c] transition-transform hover:scale-105"
                              style={{
                                borderColor: isTarget
                                  ? accentColor
                                  : "rgba(255,255,255,0.16)",
                                boxShadow: isTarget
                                  ? `0 0 12px ${accentColor}66`
                                  : undefined,
                              }}
                            >
                              {info?.iconUrl && (
                                <img
                                  src={info.iconUrl}
                                  alt={info.name}
                                  className="h-full w-full object-cover"
                                />
                              )}
                            </button>
                          );
                        })}
                      </div>

                      <div
                        className={`font-mono text-xs font-bold leading-tight tabular-nums ${wrColorClass(
                          set.winRate
                        )}`}
                      >
                        {fmtPct(set.winRate)}
                      </div>
                      <div className="font-mono text-[10px] leading-tight text-[#71717a] tabular-nums">
                        {set.pickRate != null ? fmtPct(set.pickRate) : "—"}
                      </div>
                      <div className="font-mono text-[9.5px] leading-tight text-[#52525b] tabular-nums">
                        {fmtCompactGames(set.games)}
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>
          )}

          {/* ROWS 1..N: ITEM 1, ITEM 2, ITEM 3 (+ ITEM 4/5) */}
          {slotRows.map((row) => {
            const validItems = row.items
              .filter(
                (i): i is ItemSlotStat_Serialize & { itemId: ItemId } => i.itemId != null
              )
              .slice(0, 8);
            if (validItems.length === 0) return null;

            return (
              <div
                key={row.label}
                className="overflow-x-auto rounded-lg border border-white/[0.06] bg-[#09090b]/65 px-3 py-3"
              >
                <div
                  className="grid items-end gap-2"
                  style={{
                    gridTemplateColumns: `84px repeat(${validItems.length}, minmax(66px, 1fr))`,
                    minWidth: `${84 + validItems.length * 72}px`,
                  }}
                >
                  <div className="flex h-full flex-col justify-end gap-1 pr-2">
                    <div className="mb-auto pt-1 text-[10.5px] font-bold uppercase tracking-[0.06em] text-[#d4d4d8]">
                      {row.label}
                    </div>
                    <div className="text-[10px] leading-tight text-[#71717a]">winrate</div>
                    <div className="text-[10px] leading-tight text-[#71717a]">pickrate</div>
                    <div className="text-[10px] leading-tight text-[#71717a]">games</div>
                  </div>

                  {validItems.map((it, idx) => {
                    const info = catalog.items.get(it.itemId);
                    const isHighlighted = highlightItemId === it.itemId;
                    const isLowSample = (it.pickRate ?? 10) < 3.0 && idx > 2;

                    return (
                      <div
                        key={it.itemId}
                        className={`flex flex-col items-center gap-1 rounded-lg py-1 transition-all duration-150 ${
                          isHighlighted
                            ? "opacity-100"
                            : highlightItemId != null
                            ? "opacity-40 hover:opacity-100"
                            : isLowSample
                            ? "opacity-35 hover:opacity-100"
                            : "opacity-100"
                        }`}
                      >
                        <button
                          type="button"
                          onClick={() => {
                            playUiTick();
                            setLockedItemId((prev) =>
                              prev === it.itemId ? null : it.itemId
                            );
                          }}
                          onMouseEnter={(e) => {
                            setHoveredItemId(it.itemId);
                            bindItemTip(e, it.itemId);
                          }}
                          onMouseMove={(e) => onMoveTooltip?.(e)}
                          onMouseLeave={() => {
                            setHoveredItemId(null);
                            onHideTooltip?.();
                          }}
                          className="tactile-press mb-1 h-8 w-8 overflow-hidden rounded-md border bg-[#14151c] transition-transform hover:scale-105"
                          style={{
                            borderColor: isHighlighted
                              ? accentColor
                              : "rgba(255,255,255,0.16)",
                            boxShadow: isHighlighted
                              ? `0 0 12px ${accentColor}66`
                              : undefined,
                          }}
                        >
                          {info?.iconUrl && (
                            <img
                              src={info.iconUrl}
                              alt={info.name}
                              className="h-full w-full object-cover"
                            />
                          )}
                        </button>

                        <div
                          className={`font-mono text-xs font-bold leading-tight tabular-nums ${wrColorClass(
                            it.winRate
                          )}`}
                        >
                          {fmtPct(it.winRate)}
                        </div>
                        <div className="font-mono text-[10px] leading-tight text-[#71717a] tabular-nums">
                          {it.pickRate != null ? fmtPct(it.pickRate) : "—"}
                        </div>
                        <div className="font-mono text-[9.5px] leading-tight text-[#52525b] tabular-nums">
                          {fmtCompactGames(it.games)}
                        </div>
                      </div>
                    );
                  })}
                </div>
              </div>
            );
          })}
        </div>
      </SpotlightCard>
    </div>
  );
}
