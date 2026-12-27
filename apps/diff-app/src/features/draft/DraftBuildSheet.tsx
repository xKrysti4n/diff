import {
  useEffect,
  useMemo,
  useRef,
  useState,
  type MouseEvent,
} from "react";
import {
  ArrowUp,
  ArrowUpRight,
  Box,
  Check,
  ChevronLeft,
  ChevronRight,
  Download,
  ExternalLink,
  Layers,
  RotateCcw,
} from "lucide-react";
import {
  commands,
  type ChampionBuild_Serialize,
  type ChampionId,
  type GameMode,
  type ItemId,
  type ItemSlotStat_Serialize,
  type Role,
  type RuneId,
  type RunePageSetup,
  type SummonerSpellId,
} from "../../bindings";
import type { GameTooltipData } from "../../components/GameTooltip";
import type { CatalogIndex } from "../../lib/catalog";
import { champSplashUrl, fmtPct, roleLabel } from "../../lib/format";
import { playBuildSelect, playSyncSuccess, playUiTick } from "../../lib/sound";
import {
  abilityIconUrl,
  buildRuneOptions,
  computeSkillPriority,
  ensureCoreSets,
  getSlotItems,
  mapSetToSlots,
  paintDockEtch,
  SHARD_FALLBACK_LABELS,
  SLOT_KEYS,
  SLOT_LABELS,
  splitRuneStyleRows,
  STYLE_META,
  type SlotKey,
} from "./draftHelpers";
import { stripHtml } from "./draftHelpers";

interface DraftBuildSheetProps {
  championId: ChampionId;
  role: Role | null;
  mode: GameMode;
  build: ChampionBuild_Serialize | null;
  loading: boolean;
  accentHex: string;
  activeDockSection: "sheet" | "matrix";
  catalog: CatalogIndex;
  onJump: (target: "top" | "sheet" | "matrix") => void;
  onOpenFullBuild: (id: ChampionId, role: Role | null, mode: GameMode) => void;
  onToast?: (msg: string) => void;
  onShowTooltip: (e: MouseEvent, data: GameTooltipData) => void;
  onMoveTooltip: (e: MouseEvent) => void;
  onHideTooltip: () => void;
}

type SortBy = "pick" | "win";
type ExplorerMode = "slots" | "sets" | "early";

const CDRAGON_STYLE_ICONS: Record<number, string> = {
  8000: "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1/perk-images/styles/7201_precision.png",
  8100: "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1/perk-images/styles/7200_domination.png",
  8200: "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1/perk-images/styles/7202_sorcery.png",
  8300: "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1/perk-images/styles/7203_whimsy.png",
  8400: "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1/perk-images/styles/7204_resolve.png",
};

function wrClass(wr: number | null | undefined, games?: number): string {
  if (wr == null) return "df-rate-mid";
  if (games != null && games < 5) return "df-rate-low";
  if (wr >= 51.5) return "df-rate-good";
  if (wr < 49.5) return "df-rate-bad";
  return "df-rate-mid";
}

function fmtCompact(games: number): string {
  if (games <= 0) return "—";
  if (games >= 10_000) return `${(games / 1000).toFixed(1)}k`;
  if (games >= 1_000) return `${(games / 1000).toFixed(1)}k`;
  return String(games);
}

export function DraftBuildSheet({
  championId,
  role,
  mode,
  build,
  loading,
  accentHex,
  activeDockSection,
  catalog,
  onJump,
  onOpenFullBuild,
  onToast,
  onShowTooltip,
  onMoveTooltip,
  onHideTooltip,
}: DraftBuildSheetProps) {
  const champ = catalog.champions.get(championId);
  const etchCanvasRef = useRef<HTMLCanvasElement | null>(null);

  const [sortBy, setSortBy] = useState<SortBy>("pick");
  const [explorerMode, setExplorerMode] = useState<ExplorerMode>("slots");
  const [setSize, setSetSize] = useState<number>(3);
  const [selectedSetIdx, setSelectedSetIdx] = useState<number>(0);
  const [customSlots, setCustomSlots] = useState<Partial<Record<SlotKey, ItemId | null>>>({});
  const [containsItemId, setContainsItemId] = useState<ItemId | "">("");
  const [selectedSpellIdx, setSelectedSpellIdx] = useState<number>(0);
  const [selectedRuneIdx, setSelectedRuneIdx] = useState<number>(0);
  const [runeTab, setRuneTab] = useState<"recommended" | "all">("recommended");
  const [customPerks, setCustomPerks] = useState<RuneId[] | null>(null);
  const [selectedStartIdx, setSelectedStartIdx] = useState<number>(0);
  const [focusedEarlyId, setFocusedEarlyId] = useState<ItemId | null>(null);
  const [failedSkills, setFailedSkills] = useState<Record<string, boolean>>({});
  const [syncing, setSyncing] = useState(false);
  const [synced, setSynced] = useState(false);

  // Reset per-champion selections cleanly when champion changes
  useEffect(() => {
    setCustomSlots({});
    setContainsItemId("");
    setSelectedSetIdx(0);
    setSelectedSpellIdx(0);
    setSelectedRuneIdx(0);
    setRuneTab("recommended");
    setCustomPerks(null);
    setSelectedStartIdx(0);
    setFocusedEarlyId(null);
    setFailedSkills({});
    setSynced(false);
  }, [championId, role]);

  // Set default item set size (prefer 3-item sets when available)
  useEffect(() => {
    if (!build) return;
    const allSets = ensureCoreSets(build);
    if (allSets.some((s) => s.items.length === 3)) setSetSize(3);
    else if (allSets.length > 0) setSetSize(allSets[0].items.length);
  }, [build]);

  // Paint the 4x4 Bayer monochrome etched splash art on the sticky dock
  useEffect(() => {
    const cv = etchCanvasRef.current;
    if (!cv || !champ) return;
    const url = champSplashUrl(champ.key);
    let cancelPaint = paintDockEtch(cv, url, accentHex);
    const ro = new ResizeObserver(() => {
      cancelPaint();
      cancelPaint = paintDockEtch(cv, url, accentHex);
    });
    ro.observe(cv);
    return () => {
      cancelPaint();
      ro.disconnect();
    };
  }, [champ, accentHex]);

  const allSets = useMemo(() => (build ? ensureCoreSets(build) : []), [build]);
  const availableSizes = useMemo(() => {
    const set = new Set(allSets.map((s) => s.items.length));
    return [...set].sort((a, b) => a - b);
  }, [allSets]);

  const setsForSize = useMemo(() => {
    const exact = allSets.filter((s) => s.items.length === setSize);
    return exact.length > 0 ? exact : allSets;
  }, [allSets, setSize]);

  const rankedSets = useMemo(() => {
    return setsForSize
      .map((s, originalIdx) => ({ ...s, originalIdx }))
      .sort((a, b) => {
        if (sortBy === "win") {
          return (b.winRate ?? 0) - (a.winRate ?? 0) || b.games - a.games;
        }
        return (b.pickRate ?? 0) - (a.pickRate ?? 0) || b.games - a.games;
      });
  }, [setsForSize, sortBy]);

  const safeSetIdx =
    selectedSetIdx < setsForSize.length ? selectedSetIdx : 0;
  const activeSet = setsForSize[safeSetIdx] ?? rankedSets[0] ?? null;

  const bootCandidates = useMemo(() => {
    if (!build) return [];
    const fromAnalytics = build.analytics.boots
      .map((b) => b.itemId)
      .filter((id): id is ItemId => id != null);
    return [...build.items.boots, ...fromAnalytics];
  }, [build]);

  const baseMappedSlots = useMemo(() => {
    if (!activeSet) {
      return build ? mapSetToSlots([...build.items.boots.slice(0, 1), ...build.items.core], bootCandidates) : {};
    }
    return mapSetToSlots(
      activeSet.items.map((x) => x.itemId),
      bootCandidates,
    );
  }, [activeSet, build, bootCandidates]);

  const hasCustomSlots = Object.keys(customSlots).length > 0;

  const activeSlots = useMemo(() => {
    const merged: Partial<Record<SlotKey, ItemId>> = { ...baseMappedSlots };
    for (const key of SLOT_KEYS) {
      if (key in customSlots) {
        const val = customSlots[key];
        if (val == null) delete merged[key];
        else merged[key] = val;
      }
    }
    return merged;
  }, [baseMappedSlots, customSlots]);

  const activePathIds = useMemo(
    () => SLOT_KEYS.map((k) => activeSlots[k]).filter((id): id is ItemId => id != null),
    [activeSlots],
  );

  // Summoner Spells options (deduplicated by sorted pair, capped to top 3 so Item Path fits above fold!)
  const spellOptions = useMemo(() => {
    if (!build) return [];
    const seen = new Set<string>();
    const raw =
      build.analytics.summonerSpells.length > 0
        ? build.analytics.summonerSpells
        : [
            {
              spells: build.summonerSpells,
              winRate: build.winRate,
              pickRate: 100,
              games: build.analytics.totalGames,
            },
          ];
    const deduped = raw.filter((sp) => {
      const key = [...sp.spells].sort((a, b) => a - b).join("-");
      if (seen.has(key)) return false;
      seen.add(key);
      return true;
    });
    return deduped.slice(0, 3);
  }, [build]);

  const safeSpellIdx =
    selectedSpellIdx < spellOptions.length ? selectedSpellIdx : 0;
  const activeSpellPair: [SummonerSpellId, SummonerSpellId] | null =
    spellOptions[safeSpellIdx]?.spells ?? build?.summonerSpells ?? null;

  // Rune options
  const allRuneOptions = useMemo(
    () => (build ? buildRuneOptions(build, catalog) : []),
    [build, catalog],
  );

  const displayedRuneOptions = useMemo(() => {
    if (runeTab === "recommended") {
      const rec = allRuneOptions.filter((r) => r.source === "recommended");
      return rec.length > 0 ? rec : allRuneOptions;
    }
    return allRuneOptions;
  }, [allRuneOptions, runeTab]);

  const safeRuneIdx =
    selectedRuneIdx < displayedRuneOptions.length ? selectedRuneIdx : 0;
  const activeRuneOption = displayedRuneOptions[safeRuneIdx] ?? allRuneOptions[0] ?? null;

  const activeRuneSetup: RunePageSetup | null = useMemo(() => {
    if (!activeRuneOption) return build?.runes ?? null;
    if (!customPerks) return activeRuneOption.setup;
    return {
      ...activeRuneOption.setup,
      selectedPerkIds: customPerks,
    };
  }, [activeRuneOption, build, customPerks]);

  const primaryStyleId = activeRuneSetup?.primaryStyleId ?? 8100;
  const subStyleId = activeRuneSetup?.subStyleId ?? 8200;
  const primaryTree = useMemo(
    () => splitRuneStyleRows(catalog.runesByStyle.get(primaryStyleId) ?? []),
    [catalog.runesByStyle, primaryStyleId],
  );
  const subTree = useMemo(
    () => splitRuneStyleRows(catalog.runesByStyle.get(subStyleId) ?? []),
    [catalog.runesByStyle, subStyleId],
  );

  const selectedPerks = activeRuneSetup?.selectedPerkIds ?? [];
  const primarySelected = useMemo(() => new Set(selectedPerks.slice(0, 4)), [selectedPerks]);
  const subSelected = useMemo(() => new Set(selectedPerks.slice(4, 6)), [selectedPerks]);
  const shardPerks = selectedPerks.slice(6, 9);

  // Starting items
  const startingSets = useMemo(() => {
    if (!build) return [];
    if (build.analytics.startingSets.length > 0) {
      return build.analytics.startingSets;
    }
    return [
      {
        items: build.items.starter.map((itemId) => ({ itemId, count: 1 })),
        winRate: build.winRate,
        pickRate: 100,
        games: build.analytics.totalGames,
        withBoots: false,
      },
    ];
  }, [build]);

  const safeStartIdx =
    selectedStartIdx < startingSets.length ? selectedStartIdx : 0;

  const activeStartIds = useMemo(() => {
    const raw =
      startingSets[safeStartIdx]?.items.flatMap((st) =>
        Array.from({ length: Math.min(2, Math.max(1, st.count)) }, () => st.itemId),
      ) ??
      build?.items.starter ??
      [];
    if ((role === "support" || build?.role === "support") && !raw.includes(3865)) {
      return [3865, ...raw];
    }
    return raw;
  }, [startingSets, safeStartIdx, build, role]);

  const situationalIds = useMemo(() => {
    if (!build) return [];
    return build.items.situational
      .filter((id) => !activePathIds.includes(id))
      .slice(0, 3);
  }, [build, activePathIds]);

  const skillPriority = useMemo(
    () => (build ? computeSkillPriority(build.skillOrder) : (["Q", "W", "E"] as const)),
    [build],
  );

  // Tooltip helpers
  const tipItem = (e: MouseEvent, itemId: ItemId) => {
    const item = catalog.items.get(itemId);
    if (!item) return;
    onShowTooltip(e, {
      title: item.name,
      badge: item.gold > 0 ? `${item.gold}g` : undefined,
      description: stripHtml(item.plaintext),
      iconUrl: item.iconUrl,
    });
  };

  const tipSpell = (e: MouseEvent, spellId: SummonerSpellId) => {
    const sp = catalog.spells.get(spellId);
    if (!sp) return;
    onShowTooltip(e, {
      title: sp.name,
      subtitle: "Summoner Spell",
      iconUrl: sp.iconUrl,
    });
  };

  const tipRune = (e: MouseEvent, runeId: RuneId, subtitle: string) => {
    const r = catalog.runes.get(runeId);
    const shardFallback = SHARD_FALLBACK_LABELS[runeId];
    if (!r && !shardFallback) return;
    onShowTooltip(e, {
      title: r?.name ?? shardFallback?.name ?? `Rune #${runeId}`,
      subtitle,
      description: stripHtml(r?.shortDesc) ?? shardFallback?.desc,
      iconUrl: r?.iconUrl,
    });
  };

  const handleToggleSlotItem = (slot: SlotKey, itemId: ItemId) => {
    playUiTick();
    setSynced(false);
    setCustomSlots((prev) => {
      const next = { ...prev };
      const current = activeSlots[slot];
      // Prevent duplicates across slots
      for (const s of SLOT_KEYS) {
        if (s !== slot && activeSlots[s] === itemId) {
          next[s] = null;
        }
      }
      if (current === itemId) {
        next[slot] = null;
      } else {
        next[slot] = itemId;
      }
      return next;
    });
  };

  const handleCustomizeRune = (rowIndex: number, isSecondary: boolean, perkId: RuneId) => {
    if (!activeRuneSetup) return;
    playUiTick();
    setSynced(false);
    const next = [...activeRuneSetup.selectedPerkIds];
    while (next.length < 9) next.push(5008);
    if (!isSecondary) {
      next[rowIndex] = perkId;
    } else {
      // Replace oldest secondary slot if picking a new minor rune
      if (next[4] !== perkId && next[5] !== perkId) {
        next[4] = next[5];
        next[5] = perkId;
      }
    }
    setCustomPerks(next);
  };

  const handleSyncSetup = async () => {
    if (!activeRuneSetup || syncing) return;
    setSyncing(true);
    try {
      const msg = await commands.importCustomSetup(
        championId,
        activeRuneSetup,
        activeSpellPair,
      );
      playSyncSuccess();
      setSynced(true);
      onToast?.(msg);
    } catch (err) {
      onToast?.(`Sync failed: ${String(err)}`);
    } finally {
      setSyncing(false);
    }
  };

  const sortSlotList = (list: ItemSlotStat_Serialize[]) => {
    return [...list].sort((a, b) => {
      if (sortBy === "win") {
        return (b.winRate ?? 0) - (a.winRate ?? 0) || b.games - a.games;
      }
      return (b.pickRate ?? 0) - (a.pickRate ?? 0) || b.games - a.games;
    });
  };

  const recentCustomItem = useMemo(() => {
    const vals = Object.values(customSlots).filter((v): v is ItemId => v != null);
    return vals.length > 0 ? vals[vals.length - 1] : null;
  }, [customSlots]);

  const matchingSetsCount = useMemo(() => {
    if (recentCustomItem == null) return 0;
    return rankedSets.filter((s) => s.items.some((i) => i.itemId === recentCustomItem)).length;
  }, [rankedSets, recentCustomItem]);

  const shortVariants = useMemo(() => {
    const top4 = rankedSets.slice(0, 4);
    if (
      !hasCustomSlots &&
      !top4.some((s) => s.originalIdx === safeSetIdx) &&
      rankedSets.length > 0
    ) {
      const found = rankedSets.find((s) => s.originalIdx === safeSetIdx);
      if (found && top4.length > 0) {
        top4[top4.length - 1] = found;
      }
    }
    return top4;
  }, [rankedSets, safeSetIdx, hasCustomSlots]);

  const filteredCoreSets = useMemo(() => {
    if (containsItemId === "") return rankedSets;
    return rankedSets.filter((s) => s.items.some((x) => x.itemId === containsItemId));
  }, [rankedSets, containsItemId]);

  const allSetItemIds = useMemo(() => {
    const ids = new Set<ItemId>();
    for (const s of setsForSize) {
      for (const st of s.items) ids.add(st.itemId);
    }
    return [...ids];
  }, [setsForSize]);

  const runePageOffset = Math.floor(safeRuneIdx / 3) * 3;
  const runePageTotal = Math.max(1, Math.ceil(displayedRuneOptions.length / 3));

  const earlyItems = useMemo(
    () => (build ? sortSlotList(build.analytics.earlyItems.filter((x) => x.itemId != null)) : []),
    [build, sortBy],
  );

  const focusedEarlyStat = useMemo(
    () => earlyItems.find((e) => e.itemId === focusedEarlyId) ?? null,
    [earlyItems, focusedEarlyId],
  );

  return (
    <>
      {/* ── STICKY BAYER-ETCHED CHAMPION DOCK ── */}
      <div className="df-dock">
        <canvas ref={etchCanvasRef} className="df-dock-etch" aria-hidden="true" />
        {champ?.iconUrl && (
          <img
            src={champ.iconUrl}
            alt={champ.name}
            draggable={false}
            className="df-dock-portrait"
          />
        )}
        <div className="min-w-0">
          <h2 className="truncate">{champ?.name ?? `#${championId}`}</h2>
          <span className="df-dock-sub">
            {role ? roleLabel(role) : build?.role ? roleLabel(build.role) : "Flex"} ·{" "}
            {build?.winRate != null ? `${fmtPct(build.winRate)} WR` : loading ? "Loading…" : "Meta"}
          </span>
        </div>

        <button
          type="button"
          className={`df-jump ${activeDockSection === "sheet" ? "is-active" : ""}`}
          onClick={() => {
            playUiTick();
            onJump("sheet");
          }}
        >
          <Layers className="h-3.5 w-3.5" />
          <span>Builds</span>
        </button>

        <button
          type="button"
          className={`df-jump ${activeDockSection === "matrix" ? "is-active" : ""}`}
          onClick={() => {
            playUiTick();
            onJump("matrix");
          }}
        >
          <Box className="h-3.5 w-3.5" />
          <span>Items</span>
        </button>

        <button
          type="button"
          className="df-jump"
          onClick={() => {
            playUiTick();
            onJump("top");
          }}
        >
          <ArrowUp className="h-3.5 w-3.5" />
          <span>Picks</span>
        </button>

        <button
          type="button"
          className="df-jump"
          title={`Open full ${champ?.name ?? "champion"} builds page`}
          onClick={() => {
            playUiTick();
            onOpenFullBuild(championId, role, mode);
          }}
        >
          <ExternalLink className="h-3.5 w-3.5" />
        </button>

        <div className="df-push" />

        {activeSpellPair && (
          <div className="df-dock-spells">
            {activeSpellPair.map((sid) => {
              const sp = catalog.spells.get(sid);
              return sp?.iconUrl ? (
                <img
                  key={sid}
                  src={sp.iconUrl}
                  alt={sp.name}
                  draggable={false}
                  onMouseEnter={(e) => tipSpell(e, sid)}
                  onMouseMove={onMoveTooltip}
                  onMouseLeave={onHideTooltip}
                />
              ) : null;
            })}
          </div>
        )}

        <button
          type="button"
          disabled={syncing || !activeRuneSetup}
          onClick={() => void handleSyncSetup()}
          className={`df-primary ${synced ? "cta-sweep" : ""}`}
        >
          {synced ? (
            <>
              <Check className="h-3.5 w-3.5 text-[#16a34a]" />
              <span>Synced</span>
            </>
          ) : (
            <>
              <Download className="h-3.5 w-3.5" />
              <span>{syncing ? "Syncing…" : "Sync setup"}</span>
            </>
          )}
        </button>
      </div>

      {/* ── 3-COLUMN BUILD SHEET ── */}
      <div id="df-sheet" className="df-sheet">
        {/* COL 1: BUILDS */}
        <div className="df-variants">
          <div className="df-heading">
            <h3>Builds</h3>
            <div className="df-tabs">
              <button
                type="button"
                className={sortBy === "pick" ? "is-on" : ""}
                onClick={() => {
                  playUiTick();
                  setSortBy("pick");
                }}
              >
                Pick rate
              </button>
              <button
                type="button"
                className={sortBy === "win" ? "is-on" : ""}
                onClick={() => {
                  playUiTick();
                  setSortBy("win");
                }}
              >
                Win rate
              </button>
            </div>
          </div>

          <div className="df-b-row is-head">
            <span>Item order</span>
            <span>WR</span>
            <span>Pick</span>
            <span title="Games">G</span>
          </div>

          {shortVariants.map((set) => {
            const isSelected = !hasCustomSlots && set.originalIdx === safeSetIdx;
            return (
              <button
                key={`${set.originalIdx}-${set.items.map((i) => i.itemId).join("-")}`}
                type="button"
                className={`df-b-row is-item ${isSelected ? "is-hot" : ""}`}
                onClick={() => {
                  playBuildSelect();
                  setSelectedSetIdx(set.originalIdx);
                  setCustomSlots({});
                  setSynced(false);
                }}
              >
                <div className="df-icons">
                  {set.items.map((st, idx) => {
                    const info = catalog.items.get(st.itemId);
                    return info?.iconUrl ? (
                      <img
                        key={`${st.itemId}-${idx}`}
                        src={info.iconUrl}
                        alt={info.name}
                        draggable={false}
                        onMouseEnter={(e) => tipItem(e, st.itemId)}
                        onMouseMove={onMoveTooltip}
                        onMouseLeave={onHideTooltip}
                      />
                    ) : null;
                  })}
                </div>

                <span className={`df-mono ${wrClass(set.winRate)}`}>
                  {fmtPct(set.winRate)}
                </span>

                <span className="df-share">
                  {fmtPct(set.pickRate)}
                  <span className="df-pline">
                    <i style={{ width: `${Math.min(100, set.pickRate ?? 0)}%` }} />
                  </span>
                </span>

                <small className="font-mono text-[11px] text-[#a1a1aa]">
                  {fmtCompact(set.games)}
                </small>
              </button>
            );
          })}

          {shortVariants.length === 0 && (
            <div className="py-8 text-center text-xs text-[#71717a]">
              {loading ? "Loading build variants…" : "No build variants available"}
            </div>
          )}

          <button
            type="button"
            className="df-all-link"
            onClick={() => {
              playUiTick();
              setExplorerMode("sets");
              onJump("matrix");
            }}
          >
            <span>All {setsForSize.length} builds</span>
            <ArrowUpRight className="h-3.5 w-3.5" />
          </button>
        </div>

        {/* COL 2: RUNES + SKILL PRIORITY */}
        <div className="df-runes">
          <div className="df-heading">
            <h3>
              Runes{" "}
              <span className="font-mono text-[10px] font-semibold text-[#a1a1aa]">WR</span>
            </h3>
            <div className="df-tabs">
              <button
                type="button"
                className={runeTab === "recommended" ? "is-on" : ""}
                onClick={() => {
                  playUiTick();
                  setRuneTab("recommended");
                  setSelectedRuneIdx(0);
                  setCustomPerks(null);
                }}
              >
                Ranked
              </button>
              <button
                type="button"
                className={runeTab === "all" ? "is-on" : ""}
                onClick={() => {
                  playUiTick();
                  setRuneTab("all");
                  setSelectedRuneIdx(0);
                  setCustomPerks(null);
                }}
              >
                Presets
              </button>
            </div>
          </div>

          {/* Compact 3-Card Rune Page Selector */}
          <div className="df-rune-opts">
            {displayedRuneOptions
              .slice(runePageOffset, runePageOffset + 3)
              .map((opt, localIdx) => {
                const idx = runePageOffset + localIdx;
                const keystoneId = opt.setup.selectedPerkIds[0];
                const keystone = catalog.runes.get(keystoneId);
                // Pick distinguishing rune or secondary tree icon so every card has 2 crisp icons
                const peerPerks = displayedRuneOptions[idx === 0 ? 1 : 0]?.setup.selectedPerkIds ?? [];
                const diffPerk = opt.setup.selectedPerkIds.find(
                  (id, pIdx) => pIdx > 0 && pIdx < 6 && !peerPerks.includes(id),
                );
                const sideId = diffPerk ?? opt.setup.selectedPerkIds[4] ?? opt.setup.selectedPerkIds[1];
                const sideRune = sideId != null ? catalog.runes.get(sideId) : undefined;
                const sideIconUrl = sideRune?.iconUrl ?? CDRAGON_STYLE_ICONS[opt.setup.subStyleId];
                const sideName = sideRune?.name ?? STYLE_META[opt.setup.subStyleId]?.name ?? "Secondary";
                const isSelected = idx === safeRuneIdx;

                return (
                  <button
                    key={opt.id}
                    type="button"
                    className={`df-rpick ${isSelected ? "is-hot" : ""}`}
                    title={`${keystone?.name ?? "Keystone"} · ${sideName}`}
                    onClick={() => {
                      playBuildSelect();
                      setSelectedRuneIdx(idx);
                      setCustomPerks(null);
                      setSynced(false);
                    }}
                  >
                    <div className="df-rpics">
                      {keystone?.iconUrl && (
                        <img src={keystone.iconUrl} alt={keystone.name} draggable={false} />
                      )}
                      {sideIconUrl && (
                        <img src={sideIconUrl} alt={sideName} draggable={false} />
                      )}
                    </div>
                    <div>
                      <span className={`df-mono ${wrClass(opt.winRate, opt.games)}`}>
                        {opt.winRate != null ? fmtPct(opt.winRate) : "—"}
                      </span>
                      <small>{opt.games > 0 ? `${fmtCompact(opt.games)} G` : "Preset"}</small>
                    </div>
                  </button>
                );
              })}
          </div>

          <div className="df-rcaption">
            <span>
              {customPerks
                ? "Custom page · Click Sync to apply"
                : activeRuneOption
                ? `${activeRuneOption.label} · ${fmtCompact(activeRuneOption.games)} games`
                : "Meta runes"}
            </span>
            {customPerks && (
              <button
                type="button"
                className="ml-2 text-[10.5px] text-[var(--accent)] hover:underline"
                onClick={() => {
                  playUiTick();
                  setCustomPerks(null);
                }}
              >
                Reset
              </button>
            )}
            {runePageTotal > 1 && (
              <div className="df-push flex items-center gap-1">
                <button
                  type="button"
                  aria-label="Previous rune pages"
                  className="flex h-5 w-5 items-center justify-center rounded hover:bg-[#1c1e28]"
                  onClick={() => {
                    playUiTick();
                    const prevPage = (Math.floor(safeRuneIdx / 3) - 1 + runePageTotal) % runePageTotal;
                    setSelectedRuneIdx(prevPage * 3);
                    setCustomPerks(null);
                  }}
                >
                  <ChevronLeft className="h-3.5 w-3.5" />
                </button>
                <small className="font-mono text-[10px]">
                  {Math.floor(safeRuneIdx / 3) + 1} / {runePageTotal}
                </small>
                <button
                  type="button"
                  aria-label="Next rune pages"
                  className="flex h-5 w-5 items-center justify-center rounded hover:bg-[#1c1e28]"
                  onClick={() => {
                    playUiTick();
                    const nextPage = (Math.floor(safeRuneIdx / 3) + 1) % runePageTotal;
                    setSelectedRuneIdx(nextPage * 3);
                    setCustomPerks(null);
                  }}
                >
                  <ChevronRight className="h-3.5 w-3.5" />
                </button>
              </div>
            )}
          </div>

          {/* Interactive Rune Trees + Shards */}
          <div className="df-rune-paths">
            {/* Primary Tree */}
            <div
              className="df-rune-tree"
              style={{
                ["--tree-c" as string]: STYLE_META[primaryStyleId]?.color ?? "#e6b968",
              }}
            >
              <strong style={{ color: STYLE_META[primaryStyleId]?.color ?? "#e6b968" }}>
                {STYLE_META[primaryStyleId]?.name ?? "Primary"}
              </strong>
              <div className={`df-rune-row is-keystone ${primaryTree.keystones.length >= 4 ? "is-four" : ""}`}>
                {primaryTree.keystones.map((r) => {
                  const lit = primarySelected.has(r.id);
                  return (
                    <button
                      key={r.id}
                      type="button"
                      className="df-rune-btn"
                      onClick={() => handleCustomizeRune(0, false, r.id)}
                      onMouseEnter={(e) =>
                        tipRune(e, r.id, `${STYLE_META[primaryStyleId]?.name ?? "Primary"} Keystone`)
                      }
                      onMouseMove={onMoveTooltip}
                      onMouseLeave={onHideTooltip}
                    >
                      <img
                        src={r.iconUrl}
                        alt={r.name}
                        draggable={false}
                        className={`df-rune-img ${lit ? "is-lit" : ""}`}
                      />
                    </button>
                  );
                })}
              </div>
              {primaryTree.tiers.map((tierRow, tIdx) => (
                <div key={tIdx} className="df-rune-row">
                  {tierRow.map((r) => {
                    const lit = primarySelected.has(r.id);
                    return (
                      <button
                        key={r.id}
                        type="button"
                        className="df-rune-btn"
                        onClick={() => handleCustomizeRune(tIdx + 1, false, r.id)}
                        onMouseEnter={(e) =>
                          tipRune(e, r.id, `${STYLE_META[primaryStyleId]?.name ?? "Primary"} Rune`)
                        }
                        onMouseMove={onMoveTooltip}
                        onMouseLeave={onHideTooltip}
                      >
                        <img
                          src={r.iconUrl}
                          alt={r.name}
                          draggable={false}
                          className={`df-rune-img ${lit ? "is-lit" : ""}`}
                        />
                      </button>
                    );
                  })}
                </div>
              ))}
            </div>

            {/* Secondary Tree + Active Shards */}
            <div
              className="df-rune-tree"
              style={{
                ["--tree-c" as string]: STYLE_META[subStyleId]?.color ?? "#818cf8",
              }}
            >
              <strong style={{ color: STYLE_META[subStyleId]?.color ?? "#818cf8" }}>
                {STYLE_META[subStyleId]?.name ?? "Secondary"}
              </strong>
              {subTree.tiers.map((tierRow, tIdx) => (
                <div key={tIdx} className="df-rune-row">
                  {tierRow.map((r) => {
                    const lit = subSelected.has(r.id);
                    return (
                      <button
                        key={r.id}
                        type="button"
                        className="df-rune-btn"
                        onClick={() => handleCustomizeRune(tIdx, true, r.id)}
                        onMouseEnter={(e) =>
                          tipRune(e, r.id, `${STYLE_META[subStyleId]?.name ?? "Secondary"} Rune`)
                        }
                        onMouseMove={onMoveTooltip}
                        onMouseLeave={onHideTooltip}
                      >
                        <img
                          src={r.iconUrl}
                          alt={r.name}
                          draggable={false}
                          className={`df-rune-img ${lit ? "is-lit" : ""}`}
                        />
                      </button>
                    );
                  })}
                </div>
              ))}

              {/* Stat Shards */}
              {shardPerks.length > 0 && (
                <div className="df-shard-row">
                  {shardPerks.map((sid, idx) => {
                    const info = catalog.runes.get(sid);
                    const fallback = SHARD_FALLBACK_LABELS[sid];
                    return (
                      <div
                        key={`${sid}-${idx}`}
                        onMouseEnter={(e) => tipRune(e, sid, "Stat Shard")}
                        onMouseMove={onMoveTooltip}
                        onMouseLeave={onHideTooltip}
                        className="flex items-center justify-center"
                      >
                        {info?.iconUrl ? (
                          <img
                            src={info.iconUrl}
                            alt={info.name}
                            draggable={false}
                            className="df-shard-img"
                          />
                        ) : (
                          <span className="df-shard-img flex items-center justify-center font-mono text-[8px] font-bold text-[#f6d78a]">
                            {(fallback?.name ?? "S").slice(0, 2)}
                          </span>
                        )}
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          </div>

          {/* Skill Priority Footer */}
          <div className="df-skill-bar">
            <small className="text-[11px] text-[#a1a1aa]">Skill priority</small>
            <div className="df-push" />
            {skillPriority.map((sk, idx) => {
              const url = abilityIconUrl(champ?.key, catalog.patch, sk);
              const imgFailed = failedSkills[sk];
              return (
                <div key={sk} className="flex items-center gap-1.5">
                  {idx > 0 && <span className="text-xs text-[#71717a]">›</span>}
                  <div className="df-skill-pill">
                    {url && !imgFailed ? (
                      <>
                        <img
                          src={url}
                          alt={sk}
                          draggable={false}
                          onError={() =>
                            setFailedSkills((prev) => ({ ...prev, [sk]: true }))
                          }
                        />
                        <b className="font-mono text-xs">{sk}</b>
                      </>
                    ) : (
                      <span className="df-skill-keycap">{sk}</span>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        </div>

        {/* COL 3: COMPACT SUMMONER SPELLS & SELECTED ITEM ROUTE */}
        <div className="df-spells">
          <div className="df-heading">
            <h3>Spells</h3>
            <small className="text-[11px] text-[#a1a1aa]">WR · Games</small>
          </div>

          {spellOptions.map((sp, idx) => {
            const isSelected = idx === safeSpellIdx;
            const nonFlash = sp.spells.find((id) => id !== 4) ?? sp.spells[1];
            const label = catalog.spells.get(nonFlash)?.name ?? "Spells";
            return (
              <button
                key={`${sp.spells[0]}-${sp.spells[1]}-${idx}`}
                type="button"
                className={`df-spell-row ${isSelected ? "is-hot" : ""}`}
                onClick={() => {
                  playBuildSelect();
                  setSelectedSpellIdx(idx);
                  setSynced(false);
                }}
              >
                <div className="df-icons">
                  {sp.spells.map((sid) => {
                    const info = catalog.spells.get(sid);
                    return info?.iconUrl ? (
                      <img
                        key={sid}
                        src={info.iconUrl}
                        alt={info.name}
                        draggable={false}
                        onMouseEnter={(e) => tipSpell(e, sid)}
                        onMouseMove={onMoveTooltip}
                        onMouseLeave={onHideTooltip}
                      />
                    ) : null;
                  })}
                </div>
                <span className="df-spell-name">{label}</span>
                <span className={`df-mono ${wrClass(sp.winRate)}`}>{fmtPct(sp.winRate)}</span>
                <small className="font-mono text-[10.5px] text-[#a1a1aa]">
                  {fmtCompact(sp.games)}G
                </small>
              </button>
            );
          })}

          <div className="df-selected-route">
            <div className="df-heading !mb-1">
              <h3>Item path</h3>
              <button
                type="button"
                className="text-xs text-[var(--accent)] hover:underline"
                onClick={() => {
                  playUiTick();
                  setExplorerMode("slots");
                  onJump("matrix");
                }}
              >
                Edit ↓
              </button>
            </div>

            <div className="df-route-row">
              <span className="df-label">Start</span>
              <div className="df-icons">
                {activeStartIds.map((id, idx) => {
                  const info = catalog.items.get(id);
                  return info?.iconUrl ? (
                    <img
                      key={`${id}-${idx}`}
                      src={info.iconUrl}
                      alt={info.name}
                      draggable={false}
                      onMouseEnter={(e) => tipItem(e, id)}
                      onMouseMove={onMoveTooltip}
                      onMouseLeave={onHideTooltip}
                    />
                  ) : null;
                })}
              </div>
            </div>

            <div className="df-route-row">
              <span className="df-label">{hasCustomSlots ? "Custom" : "Core"}</span>
              <div className="df-icons">
                {activePathIds.map((id, idx) => {
                  const info = catalog.items.get(id);
                  return (
                    <div key={`${id}-${idx}`} className="flex items-center gap-1">
                      {idx > 0 && activePathIds.length < 5 && (
                        <span className="text-xs text-[#71717a]">›</span>
                      )}
                      {info?.iconUrl && (
                        <img
                          src={info.iconUrl}
                          alt={info.name}
                          draggable={false}
                          onMouseEnter={(e) => tipItem(e, id)}
                          onMouseMove={onMoveTooltip}
                          onMouseLeave={onHideTooltip}
                        />
                      )}
                    </div>
                  );
                })}
              </div>
            </div>

            {situationalIds.length > 0 && (
              <div className="df-route-row">
                <span className="df-label">Situational</span>
                <div className="df-icons">
                  {situationalIds.map((id) => {
                    const info = catalog.items.get(id);
                    return info?.iconUrl ? (
                      <img
                        key={id}
                        src={info.iconUrl}
                        alt={info.name}
                        draggable={false}
                        onMouseEnter={(e) => tipItem(e, id)}
                        onMouseMove={onMoveTooltip}
                        onMouseLeave={onHideTooltip}
                      />
                    ) : null;
                  })}
                </div>
              </div>
            )}
          </div>
        </div>
      </div>

      <div className="dither-rule" />

      {/* ── ITEM EXPLORER (BY SLOT / CORE SETS / EARLY GAME) ── */}
      <div id="df-matrix" className="df-matrix">
        <div className="df-explore-head">
          <h2>Item explorer</h2>
          <div className="df-tabs">
            {(
              [
                ["slots", "By slot"],
                ["sets", "Core sets"],
                ["early", "Early game"],
              ] as Array<[ExplorerMode, string]>
            ).map(([m, label]) => (
              <button
                key={m}
                type="button"
                className={explorerMode === m ? "is-on" : ""}
                onClick={() => {
                  playUiTick();
                  if (m !== "sets") setContainsItemId("");
                  setExplorerMode(m);
                }}
              >
                {label}
              </button>
            ))}
          </div>

          <div className="df-push" />

          <div className="df-tabs">
            <button
              type="button"
              className={sortBy === "pick" ? "is-on" : ""}
              onClick={() => {
                playUiTick();
                setSortBy("pick");
              }}
            >
              Pick rate
            </button>
            <button
              type="button"
              className={sortBy === "win" ? "is-on" : ""}
              onClick={() => {
                playUiTick();
                setSortBy("win");
              }}
            >
              Win rate
            </button>
          </div>
        </div>

        {/* MODE 1: BY SLOT */}
        {explorerMode === "slots" && build && (
          <>
            <div className="df-tools">
              <span className="df-label">Your path</span>
              <div className="df-path-mini">
                {SLOT_KEYS.map((k, idx) => {
                  const id = activeSlots[k];
                  const info = id != null ? catalog.items.get(id) : null;
                  return (
                    <div key={k} className="flex items-center gap-1">
                      {idx > 0 && <span className="text-xs text-[#71717a]">›</span>}
                      {info?.iconUrl ? (
                        <img
                          src={info.iconUrl}
                          alt={info.name}
                          draggable={false}
                          onMouseEnter={(e) => tipItem(e, id!)}
                          onMouseMove={onMoveTooltip}
                          onMouseLeave={onHideTooltip}
                        />
                      ) : (
                        <span className="df-free-slot">{idx === 1 ? "B" : idx === 0 ? "1" : idx}</span>
                      )}
                    </div>
                  );
                })}
              </div>

              <button
                type="button"
                className="df-soft"
                disabled={!hasCustomSlots}
                onClick={() => {
                  playUiTick();
                  setCustomSlots({});
                }}
              >
                <RotateCcw className="h-3 w-3" />
                <span>Reset</span>
              </button>

              {recentCustomItem != null && (
                <button
                  type="button"
                  className="df-soft df-accent-text"
                  disabled={matchingSetsCount === 0}
                  onClick={() => {
                    playUiTick();
                    setContainsItemId(recentCustomItem);
                    setExplorerMode("sets");
                  }}
                >
                  {matchingSetsCount} matching sets →
                </button>
              )}

              <small className="df-push hidden text-xs text-[#a1a1aa] xl:inline">
                WR · Pick rate · Avg. buy time
              </small>
            </div>

            <div className="df-slot-grid">
              {SLOT_KEYS.map((slotKey) => {
                const items = sortSlotList(getSlotItems(build, slotKey)).slice(0, 6);
                return (
                  <div key={slotKey} className="df-slot-col">
                    <h3>
                      <span>{SLOT_LABELS[slotKey]}</span>
                      <small>{items.length}</small>
                    </h3>
                    {items.length > 0 ? (
                      items.map((st) => {
                        const id = st.itemId!;
                        const info = catalog.items.get(id);
                        const chosen = activeSlots[slotKey] === id;
                        return (
                          <button
                            key={id}
                            type="button"
                            className={`df-tile ${chosen ? "is-chosen" : ""}`}
                            onClick={() => handleToggleSlotItem(slotKey, id)}
                            onMouseEnter={(e) => tipItem(e, id)}
                            onMouseMove={onMoveTooltip}
                            onMouseLeave={onHideTooltip}
                          >
                            {chosen && <span className="df-tile-check">✓</span>}
                            <div className="df-flex !gap-2">
                              {info?.iconUrl && (
                                <img
                                  src={info.iconUrl}
                                  alt={info.name}
                                  draggable={false}
                                  className="df-tile-icon"
                                />
                              )}
                              <div className="min-w-0">
                                <div className={`df-mono ${wrClass(st.winRate)}`}>
                                  {fmtPct(st.winRate)}
                                </div>
                                <div className="font-mono text-[10px] text-[#a1a1aa]">
                                  {fmtCompact(st.games)} {st.games === 1 ? "game" : "games"}
                                </div>
                              </div>
                            </div>
                            <span className="df-tile-name">{info?.name ?? `#${id}`}</span>
                            <div className="df-pline">
                              <i style={{ width: `${Math.min(100, st.pickRate ?? 0)}%` }} />
                            </div>
                            <div className="mt-1.5 flex items-center font-mono text-[10px] text-[#a1a1aa]">
                              <span>{fmtPct(st.pickRate)} PR</span>
                              {st.avgTimeMin != null && (
                                <span className="df-push">{st.avgTimeMin}m</span>
                              )}
                            </div>
                          </button>
                        );
                      })
                    ) : (
                      <div className="df-empty-slot">—</div>
                    )}
                  </div>
                );
              })}
            </div>
            <p className="df-note">
              Each column shows independent purchases. Selecting an item updates your active path for reference.
            </p>
          </>
        )}

        {/* MODE 2: CORE SETS */}
        {explorerMode === "sets" && build && (
          <>
            <div className="df-tools">
              {availableSizes.length > 1 && (
                <>
                  <span className="df-label">Items</span>
                  <div className="df-tabs">
                    {availableSizes.map((len) => (
                      <button
                        key={len}
                        type="button"
                        className={setSize === len ? "is-on" : ""}
                        onClick={() => {
                          playUiTick();
                          setSetSize(len);
                          setContainsItemId("");
                          setSelectedSetIdx(0);
                          setCustomSlots({});
                        }}
                      >
                        {len}
                      </button>
                    ))}
                  </div>
                </>
              )}

              <span className="df-label">Contains</span>
              <select
                className="df-select"
                value={containsItemId}
                onChange={(e) => {
                  const val = e.target.value;
                  setContainsItemId(val === "" ? "" : Number(val));
                }}
              >
                <option value="">All items</option>
                {allSetItemIds.map((id) => (
                  <option key={id} value={id}>
                    {catalog.items.get(id)?.name ?? `#${id}`}
                  </option>
                ))}
              </select>

              <span className="df-push" />
              <small className="text-xs text-[#a1a1aa]">
                {filteredCoreSets.length} sets · {fmtCompact(build.analytics.totalGames)} games
              </small>
              <button
                type="button"
                className="df-soft"
                onClick={() => {
                  playUiTick();
                  onJump("sheet");
                }}
              >
                View setup ↑
              </button>
            </div>

            <div className="df-set-grid">
              {filteredCoreSets.map((set, visualIdx) => {
                const isSelected = !hasCustomSlots && set.originalIdx === safeSetIdx;
                return (
                  <button
                    key={`${set.originalIdx}-${set.items.map((x) => x.itemId).join("-")}`}
                    type="button"
                    className={`df-set-card ${isSelected ? "is-chosen" : ""}`}
                    onClick={() => {
                      playBuildSelect();
                      setSelectedSetIdx(set.originalIdx);
                      setCustomSlots({});
                      setSynced(false);
                    }}
                  >
                    <div className="flex items-center justify-between">
                      <span
                        className={`df-label ${isSelected ? "!text-[var(--accent)]" : ""}`}
                      >
                        {isSelected
                          ? "Selected"
                          : visualIdx === 0
                          ? "Most played"
                          : `Set ${visualIdx + 1}`}
                      </span>
                      <span className="text-xs text-[var(--accent)]">
                        {isSelected ? "✓" : ""}
                      </span>
                    </div>

                    <div className="df-icons">
                      {set.items.map((st, idx) => {
                        const info = catalog.items.get(st.itemId);
                        return (
                          <div key={`${st.itemId}-${idx}`} className="flex items-center gap-1">
                            {idx > 0 && <span className="text-xs text-[#71717a]">›</span>}
                            {info?.iconUrl && (
                              <img
                                src={info.iconUrl}
                                alt={info.name}
                                draggable={false}
                                onMouseEnter={(e) => tipItem(e, st.itemId)}
                                onMouseMove={onMoveTooltip}
                                onMouseLeave={onHideTooltip}
                              />
                            )}
                          </div>
                        );
                      })}
                    </div>

                    <div className="flex items-center justify-between text-xs">
                      <span className="text-[#a1a1aa]">Win rate</span>
                      <span className={`df-mono ${wrClass(set.winRate)}`}>
                        {fmtPct(set.winRate)}
                      </span>
                    </div>
                    <div className="df-pline my-2">
                      <i style={{ width: `${Math.min(100, set.pickRate ?? 0)}%` }} />
                    </div>
                    <div className="flex items-center justify-between text-[11px] text-[#a1a1aa]">
                      <span>Pick rate</span>
                      <span className="font-mono font-semibold text-[#e4e4e7]">
                        {fmtPct(set.pickRate)}
                      </span>
                    </div>
                    <div className="mt-1 flex items-center justify-between text-[11px] text-[#a1a1aa]">
                      <span>Games</span>
                      <span className="font-mono font-semibold text-[#e4e4e7]">
                        {fmtCompact(set.games)}
                      </span>
                    </div>
                  </button>
                );
              })}
            </div>
            <p className="df-note">Pick a set to replace your active item path above.</p>
          </>
        )}

        {/* MODE 3: EARLY GAME */}
        {explorerMode === "early" && build && (
          <>
            <div className="df-section-block">
              <h3>Starting items</h3>
              <div className="df-start-lane">
                {startingSets.map((st, idx) => {
                  const rawIds = st.items.flatMap((x) =>
                    Array.from({ length: Math.min(2, Math.max(1, x.count)) }, () => x.itemId),
                  );
                  const displayIds =
                    (role === "support" || build.role === "support") && !rawIds.includes(3865)
                      ? [3865, ...rawIds]
                      : rawIds;
                  const chosen = idx === safeStartIdx;
                  return (
                    <button
                      key={idx}
                      type="button"
                      className={`df-start-card ${chosen ? "is-chosen" : ""}`}
                      onClick={() => {
                        playBuildSelect();
                        setSelectedStartIdx(idx);
                        setSynced(false);
                      }}
                    >
                      <div className="df-icons">
                        {displayIds.map((id, i) => {
                          const info = catalog.items.get(id);
                          return info?.iconUrl ? (
                            <img
                              key={`${id}-${i}`}
                              src={info.iconUrl}
                              alt={info.name}
                              draggable={false}
                              onMouseEnter={(e) => tipItem(e, id)}
                              onMouseMove={onMoveTooltip}
                              onMouseLeave={onHideTooltip}
                            />
                          ) : null;
                        })}
                      </div>
                      <div>
                        <div className={`df-mono ${wrClass(st.winRate)}`}>
                          {fmtPct(st.winRate)} WR
                        </div>
                        <div className="mt-0.5 font-mono text-[10.5px] text-[#a1a1aa]">
                          {fmtPct(st.pickRate)} picked · {fmtCompact(st.games)} games
                        </div>
                      </div>
                    </button>
                  );
                })}
              </div>
            </div>

            <div className="df-section-block !border-b-0">
              <h3>First 10 minutes</h3>
              <div className="df-early-grid">
                {earlyItems.slice(0, 12).map((st) => {
                  const id = st.itemId!;
                  const info = catalog.items.get(id);
                  const focused = focusedEarlyId === id;
                  return (
                    <button
                      key={id}
                      type="button"
                      className={`df-tile ${focused ? "is-chosen" : ""}`}
                      onClick={() => {
                        playUiTick();
                        setFocusedEarlyId(id);
                      }}
                      onMouseEnter={(e) => tipItem(e, id)}
                      onMouseMove={onMoveTooltip}
                      onMouseLeave={onHideTooltip}
                    >
                      <div className="df-flex !gap-2">
                        {info?.iconUrl && (
                          <img
                            src={info.iconUrl}
                            alt={info.name}
                            draggable={false}
                            className="df-tile-icon"
                          />
                        )}
                        <div className="min-w-0">
                          <div className={`df-mono ${wrClass(st.winRate)}`}>
                            {fmtPct(st.winRate)}
                          </div>
                          <div className="font-mono text-[10px] text-[#a1a1aa]">
                            {fmtCompact(st.games)} {st.games === 1 ? "game" : "games"}
                          </div>
                        </div>
                      </div>
                      <span className="df-tile-name">{info?.name ?? `#${id}`}</span>
                      <div className="df-pline">
                        <i style={{ width: `${Math.min(100, st.pickRate ?? 0)}%` }} />
                      </div>
                      <div className="mt-1.5 flex items-center font-mono text-[10px] text-[#a1a1aa]">
                        <span>{fmtPct(st.pickRate)} PR</span>
                        {st.avgTimeMin != null && (
                          <span className="df-push">{st.avgTimeMin}m</span>
                        )}
                      </div>
                    </button>
                  );
                })}
              </div>
              <p className="df-note">
                {focusedEarlyStat && focusedEarlyStat.itemId != null ? (
                  <>
                    <strong className="text-[#f4f4f6]">
                      {catalog.items.get(focusedEarlyStat.itemId)?.name ??
                        `#${focusedEarlyStat.itemId}`}
                    </strong>
                    {" · "}
                    {catalog.items.get(focusedEarlyStat.itemId)?.gold ?? 0}g
                    {focusedEarlyStat.avgTimeMin != null
                      ? ` · Average purchase at ${focusedEarlyStat.avgTimeMin} min`
                      : ""}
                    {" · "}
                    {fmtCompact(focusedEarlyStat.games)} games
                  </>
                ) : (
                  "Click an early item for its average purchase time and gold cost."
                )}
              </p>
            </div>
          </>
        )}
      </div>
    </>
  );
}
