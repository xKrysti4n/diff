import {
  type CSSProperties,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import {
  ArrowLeft,
  ArrowRight,
  Box,
  Check,
  ChevronDown,
  ChevronRight,
  Download,
  Flame,
  Hexagon,
  Layers,
  Pin,
  PinOff,
  RotateCcw,
  Search,
  Snowflake,
  Sparkles,
  Swords,
  TrendingUp,
  X,
} from "lucide-react";
import {
  commands,
  type ChampionBuild_Serialize,
  type ChampionId,
  type GameMode,
  type ItemId,
  type MatchupEntry,
  type Role,
  type RuneId,
  type RuneInfo,
  type SkillKey,
} from "../../bindings";
import { CommandPalette } from "../../components/CommandPalette";
import { GameTooltip, useGameTooltip } from "../../components/GameTooltip";
import { RoleIcon } from "../../components/RoleIcon";
import type { CatalogIndex } from "../../lib/catalog";
import {
  champSplashUrl,
  fmtInt,
  fmtPct,
  modeLabel,
  rarityBadgeClass,
  roleLabel,
} from "../../lib/format";
import {
  playBuildSelect,
  playSyncSuccess,
  playUiTick,
} from "../../lib/sound";
import {
  drawHeroSplash,
  getChampionRegionProfile,
} from "./championRegions";
import { drawRegionLandscape } from "./regionRenderers";
import "./champion.css";

interface ChampionViewProps {
  catalog: CatalogIndex;
  championId: ChampionId;
  mode: GameMode;
  role: Role | null;
  isPinned?: boolean;
  onTogglePin?: () => void;
  onModeChange: (mode: GameMode) => void;
  onSelectChampion: (id: ChampionId, role: Role | null) => void;
  onBack: () => void;
  onToast: (msg: string) => void;
}

type BuildTab = "overview" | "items" | "matchups" | "augments";
type MatchupSort = "strong" | "weak" | "games";
type SetSizeTab = 2 | 3 | 4 | 5;

interface BuildChoice {
  id: string;
  label: string;
  icon: "star" | "trend" | "flame";
  winRate: number;
  games: number;
  items: ItemId[];
}

const MODES: GameMode[] = ["rankedSolo", "aram", "aramMayhem", "arena"];

const EMERALD_CREST =
  "https://raw.communitydragon.org/latest/plugins/rcp-fe-lol-static-assets/global/default/images/ranked-mini-crests/emerald.svg";

const CDRAGON_STYLES =
  "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1/perk-images/styles";

const STYLE_META: Record<number, { name: string; color: string; icon: string }> = {
  8000: { name: "Precision", color: "#e6b968", icon: `${CDRAGON_STYLES}/7201_precision.png` },
  8100: { name: "Domination", color: "#fa727a", icon: `${CDRAGON_STYLES}/7200_domination.png` },
  8200: { name: "Sorcery", color: "#9c9bff", icon: `${CDRAGON_STYLES}/7202_sorcery.png` },
  8300: { name: "Inspiration", color: "#67c6ed", icon: `${CDRAGON_STYLES}/7203_whimsy.png` },
  8400: { name: "Resolve", color: "#72d999", icon: `${CDRAGON_STYLES}/7204_resolve.png` },
};

const SHARD_ROWS: Array<Array<{ id: RuneId; label: string; short: string }>> = [
  [
    { id: 5008, label: "+9 Adaptive Force", short: "AF" },
    { id: 5005, label: "+10% Attack Speed", short: "AS" },
    { id: 5007, label: "+8 Ability Haste", short: "AH" },
  ],
  [
    { id: 5008, label: "+9 Adaptive Force", short: "AF" },
    { id: 5010, label: "+2% Move Speed", short: "MS" },
    { id: 5001, label: "+10–180 Health Scaling", short: "HP+" },
  ],
  [
    { id: 5011, label: "+65 Flat Health", short: "HP" },
    { id: 5013, label: "+10% Tenacity & Slow Resist", short: "TEN" },
    { id: 5001, label: "+10–180 Health Scaling", short: "HP+" },
  ],
];

const SKILL_ROWS: SkillKey[] = ["Q", "W", "E", "R"];

function normalizeDdragonPatch(patch: string): string {
  const parts = patch.split(".");
  if (parts.length >= 3) return patch;
  if (parts.length === 2) return `${parts[0]}.${parts[1]}.1`;
  return "15.1.1";
}

function fmtCompactGames(games: number): string {
  if (games <= 0) return "—";
  if (games >= 100_000) return `${(games / 1000).toFixed(0)}k`;
  if (games >= 1_000) return `${(games / 1000).toFixed(1)}k`;
  return fmtInt(games);
}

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

function splitStyleRows(list: RuneInfo[]): { keystones: RuneInfo[]; tiers: RuneInfo[][] } {
  const keystones = list.filter((r) => r.isKeystone);
  const minors = list.filter((r) => !r.isKeystone);
  const tiers: RuneInfo[][] = [];
  if (minors.length > 0) {
    const perRow = Math.ceil(minors.length / 3);
    for (let i = 0; i < minors.length; i += perRow) {
      tiers.push(minors.slice(i, i + perRow));
    }
  }
  return { keystones, tiers };
}

function ModeIcon({ mode, className = "h-3.5 w-3.5" }: { mode: GameMode; className?: string }) {
  switch (mode) {
    case "rankedSolo":
      return <Swords className={className} />;
    case "aram":
      return <Snowflake className={className} />;
    case "aramMayhem":
      return <Flame className={className} />;
    case "arena":
      return <Hexagon className={className} />;
    default:
      return <Swords className={className} />;
  }
}

function AbilityIcon({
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
      <span className="bv-game bv-sk flex items-center justify-center font-mono text-[10px] font-bold text-[#e4e4e7]">
        {skill}
      </span>
    );
  }

  return (
    <span className="bv-game bv-sk">
      <img
        src={url}
        alt={skill}
        draggable={false}
        onError={() => setFailed(true)}
      />
    </span>
  );
}

export function ChampionView({
  catalog,
  championId,
  mode,
  role,
  isPinned = false,
  onTogglePin,
  onModeChange,
  onSelectChampion,
  onBack,
  onToast,
}: ChampionViewProps) {
  const [build, setBuild] = useState<ChampionBuild_Serialize | null>(null);
  const [loading, setLoading] = useState(true);
  const [tab, setTab] = useState<BuildTab>("overview");
  const [selectedChoiceIdx, setSelectedChoiceIdx] = useState(0);
  const [customPerks, setCustomPerks] = useState<RuneId[] | null>(null);
  const [importing, setImporting] = useState(false);
  const [synced, setSynced] = useState(false);
  const [importingSpells, setImportingSpells] = useState(false);
  const [switcherOpen, setSwitcherOpen] = useState(false);
  const [modeMenuOpen, setModeMenuOpen] = useState(false);
  const [setSize, setSetSize] = useState<SetSizeTab>(3);
  const [matchSearch, setMatchSearch] = useState("");
  const [matchSort, setMatchSort] = useState<MatchupSort>("strong");
  const [hoveredLevel, setHoveredLevel] = useState<number | null>(null);
  const [hoveredItemId, setHoveredItemId] = useState<ItemId | null>(null);
  const [duelMatchup, setDuelMatchup] = useState<MatchupEntry | null>(null);
  const [splashRendered, setSplashRendered] = useState(false);

  const stageRef = useRef<HTMLDivElement>(null);
  const centerRef = useRef<HTMLDivElement>(null);
  const splashCanvasRef = useRef<HTMLCanvasElement>(null);
  const westCanvasRef = useRef<HTMLCanvasElement>(null);
  const eastCanvasRef = useRef<HTMLCanvasElement>(null);
  const lastRegionRef = useRef<string>("");
  const splashImgRef = useRef<HTMLImageElement | null>(null);

  const tooltip = useGameTooltip();
  const champ = catalog.champions.get(championId);
  const regionProfile = useMemo(
    () => getChampionRegionProfile(champ?.key, champ?.tags),
    [champ?.key, champ?.tags],
  );
  const splashUrl = champ?.key ? champSplashUrl(champ.key) : null;
  const isRanked = mode === "rankedSolo";

  // Fetch real champion build from backend
  useEffect(() => {
    let active = true;
    setLoading(true);
    setSynced(false);
    setSelectedChoiceIdx(0);
    setCustomPerks(null);
    setDuelMatchup(null);
    setMatchSearch("");
    setTab("overview");
    if (centerRef.current) centerRef.current.scrollTop = 0;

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

  // Paint dithered hero splash + widescreen 13-region side landscapes
  const paintHero = useCallback(() => {
    const canvas = splashCanvasRef.current;
    const img = splashImgRef.current;
    if (!canvas || !img) return;
    const ok = drawHeroSplash(
      canvas,
      img,
      regionProfile.tone,
      regionProfile.cross,
      champ?.key,
    );
    setSplashRendered(ok);
  }, [regionProfile.tone, regionProfile.cross, champ?.key]);

  const paintScenery = useCallback(() => {
    const stageEl = stageRef.current;
    if (!stageEl || stageEl.clientWidth < 1390) return;
    if (lastRegionRef.current === regionProfile.region) return;
    if (westCanvasRef.current) {
      drawRegionLandscape(westCanvasRef.current, regionProfile.region, false);
    }
    if (eastCanvasRef.current) {
      drawRegionLandscape(eastCanvasRef.current, regionProfile.region, true);
    }
    lastRegionRef.current = regionProfile.region;
  }, [regionProfile.region]);

  useEffect(() => {
    setSplashRendered(false);
    splashImgRef.current = null;
    if (!splashUrl) return;
    let active = true;
    const img = new Image();
    img.crossOrigin = "anonymous";
    img.onload = () => {
      if (!active) return;
      splashImgRef.current = img;
      paintHero();
    };
    img.src = splashUrl;
    return () => {
      active = false;
    };
  }, [splashUrl, paintHero]);

  useEffect(() => {
    lastRegionRef.current = "";
    paintScenery();
  }, [paintScenery]);

  useEffect(() => {
    const el = stageRef.current;
    if (!el) return;
    const ro = new ResizeObserver(() => {
      paintHero();
      paintScenery();
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, [paintHero, paintScenery]);

  // Build 3 choice cards (Recommended, Highest WR, Most played) from analytics.coreSets
  const buildChoices = useMemo<BuildChoice[]>(() => {
    if (!build) return [];
    const sets = build.analytics.coreSets;
    const fallbackItems = build.items.core.slice(0, 3);
    const baseWr = build.winRate ?? 50;
    const baseGames = build.analytics.totalGames;

    if (sets.length === 0) {
      return [
        {
          id: "rec",
          label: "Recommended",
          icon: "star",
          winRate: baseWr,
          games: baseGames,
          items: fallbackItems,
        },
      ];
    }

    const bestSorted = [...sets].sort((a, b) => {
      const sa = (a.winRate ?? 50) + Math.log10(Math.max(10, a.games)) * 1.4;
      const sb = (b.winRate ?? 50) + Math.log10(Math.max(10, b.games)) * 1.4;
      return sb - sa;
    });
    const minGames = Math.max(15, (sets[0]?.games ?? 0) * 0.05);
    const wrSorted = [...sets].sort((a, b) => {
      const qa = a.games >= minGames ? 1 : 0;
      const qb = b.games >= minGames ? 1 : 0;
      if (qa !== qb) return qb - qa;
      return (b.winRate ?? 0) - (a.winRate ?? 0);
    });
    const commonSorted = [...sets].sort((a, b) => b.games - a.games);

    const pickUnique = (
      candidates: typeof sets,
      usedSigs: Set<string>,
    ) => {
      for (const s of candidates) {
        const sig = s.items.slice(0, 3).map((x) => x.itemId).join("-");
        if (!usedSigs.has(sig) && s.items.length > 0) {
          usedSigs.add(sig);
          return s;
        }
      }
      return candidates[0] ?? null;
    };

    const used = new Set<string>();
    const rec = pickUnique(bestSorted, used);
    const highWr = pickUnique(wrSorted, used);
    const common = pickUnique(commonSorted, used);

    const out: BuildChoice[] = [];
    if (rec) {
      out.push({
        id: "rec",
        label: "Recommended",
        icon: "star",
        winRate: rec.winRate ?? baseWr,
        games: rec.games,
        items: rec.items.map((x) => x.itemId).slice(0, 5),
      });
    }
    if (highWr && highWr !== rec) {
      out.push({
        id: "wr",
        label: "Highest WR",
        icon: "trend",
        winRate: highWr.winRate ?? baseWr,
        games: highWr.games,
        items: highWr.items.map((x) => x.itemId).slice(0, 5),
      });
    }
    if (common && common !== rec && common !== highWr) {
      out.push({
        id: "common",
        label: "Most played",
        icon: "flame",
        winRate: common.winRate ?? baseWr,
        games: common.games,
        items: common.items.map((x) => x.itemId).slice(0, 5),
      });
    }
    return out;
  }, [build]);

  const activeChoice = buildChoices[selectedChoiceIdx] ?? buildChoices[0] ?? null;

  // Active runes (supports local click customization + Reset)
  const activePerks = useMemo<RuneId[]>(() => {
    if (customPerks) return customPerks;
    return build?.runes.selectedPerkIds ?? [];
  }, [customPerks, build?.runes.selectedPerkIds]);

  const runesDirty = useMemo(() => {
    if (!customPerks || !build) return false;
    return customPerks.some((id, i) => id !== build.runes.selectedPerkIds[i]);
  }, [customPerks, build]);

  const runeTrees = useMemo(() => {
    if (!build) return null;
    const primaryId = build.runes.primaryStyleId || 8000;
    const subId = build.runes.subStyleId || 8400;
    const byStyle = new Map<number, RuneInfo[]>();
    for (const r of catalog.runes.values()) {
      const list = byStyle.get(r.styleId) ?? [];
      list.push(r);
      byStyle.set(r.styleId, list);
    }
    for (const list of byStyle.values()) list.sort((a, b) => a.id - b.id);
    return {
      primaryId,
      subId,
      primary: splitStyleRows(byStyle.get(primaryId) ?? []),
      secondary: splitStyleRows(byStyle.get(subId) ?? []),
    };
  }, [build, catalog.runes]);

  const handleToggleRune = (runeId: RuneId, slotIdx: number, isSecondary: boolean) => {
    if (!build) return;
    playUiTick();
    setSynced(false);
    const next = [...activePerks];
    while (next.length < 9) next.push(0);

    if (!isSecondary) {
      next[slotIdx] = runeId;
    } else if (runeTrees) {
      const second = [next[4], next[5]];
      if (second.includes(runeId)) return;
      const tierRunes = runeTrees.secondary.tiers[slotIdx]?.map((r) => r.id) ?? [];
      const sameRowIdx = second.findIndex((id) => tierRunes.includes(id));
      if (sameRowIdx !== -1) {
        second[sameRowIdx] = runeId;
      } else {
        second[0] = second[1];
        second[1] = runeId;
      }
      next[4] = second[0];
      next[5] = second[1];
    }
    setCustomPerks(next);
  };

  const handleCycleShard = (rowIdx: number) => {
    if (!build) return;
    playUiTick();
    setSynced(false);
    const row = SHARD_ROWS[rowIdx];
    const next = [...activePerks];
    while (next.length < 9) next.push(0);
    const curIdx = row.findIndex((s) => s.id === next[6 + rowIdx]);
    next[6 + rowIdx] = row[(curIdx + 1) % row.length].id;
    setCustomPerks(next);
  };

  // Item path (Start -> 1st -> Boots -> 2nd -> 3rd -> 4th -> 5th) with boots deduplicated
  const itemRoute = useMemo(() => {
    if (!build) {
      return {
        starter: [] as ItemId[],
        stops: [] as Array<{ id: ItemId; label: string }>,
        situational: [] as ItemId[],
      };
    }

    const bootIds = new Set<ItemId>([
      1001, 2422, 3006, 3009, 3010, 3013, 3020, 3047, 3111, 3117, 3158,
      3170, 3171, 3172, 3173, 3174, 3175, 3176,
      ...build.items.boots,
      ...build.analytics.boots
        .map((b) => b.itemId)
        .filter((id): id is ItemId => id !== null),
    ]);

    const starter =
      build.analytics.startingSets[0]?.items.map((x) => x.itemId) ??
      build.items.starter;
    const rawCore = activeChoice?.items.length ? activeChoice.items : build.items.core;

    const bootInCore = rawCore.find((id) => bootIds.has(id));
    const bootId =
      bootInCore ??
      build.analytics.boots.find((b) => b.itemId !== null)?.itemId ??
      build.items.boots[0] ??
      null;

    const nonBootCore = rawCore.filter((id) => !bootIds.has(id));

    const used = new Set<ItemId>();
    if (bootId !== null) used.add(bootId);

    const legendaries: ItemId[] = [];
    const pushUnique = (id: ItemId | null | undefined) => {
      if (id == null || used.has(id) || bootIds.has(id)) return;
      used.add(id);
      legendaries.push(id);
    };

    for (const id of nonBootCore) pushUnique(id);
    for (const id of build.items.core) pushUnique(id);
    for (const slot of [
      build.analytics.item1,
      build.analytics.item2,
      build.analytics.item3,
      build.analytics.item4,
      build.analytics.item5,
    ]) {
      for (const s of slot) {
        if (legendaries.length >= 5) break;
        pushUnique(s.itemId);
      }
    }
    for (const id of build.items.situational) {
      if (legendaries.length >= 5) break;
      pushUnique(id);
    }

    const stops: Array<{ id: ItemId; label: string }> = [];
    if (legendaries[0]) stops.push({ id: legendaries[0], label: "1st" });
    if (bootId !== null) stops.push({ id: bootId, label: "Boots" });
    if (legendaries[1]) stops.push({ id: legendaries[1], label: "2nd" });
    if (legendaries[2]) stops.push({ id: legendaries[2], label: "3rd" });
    if (legendaries[3]) stops.push({ id: legendaries[3], label: "4th" });
    if (legendaries[4]) stops.push({ id: legendaries[4], label: "5th" });

    const situational = build.items.situational
      .filter((id) => !used.has(id) && !bootIds.has(id))
      .slice(0, 4);
    return { starter, stops, situational };
  }, [build, activeChoice]);

  // Matchups derived lists
  const { strongVs, weakVs, filteredMatchups } = useMemo(() => {
    if (!build) return { strongVs: [], weakVs: [], filteredMatchups: [] };
    const sortedBest = [...build.matchups].sort((a, b) => (b.delta ?? 0) - (a.delta ?? 0));
    const sortedWorst = [...build.matchups].sort((a, b) => (a.delta ?? 0) - (b.delta ?? 0));

    const q = matchSearch.trim().toLowerCase().replace(/[ ’']/g, "");
    const list = build.matchups.filter((m) => {
      if (!q) return true;
      const opp = catalog.champions.get(m.opponentId);
      const name = (opp?.name ?? "").toLowerCase().replace(/[ ’']/g, "");
      return name.includes(q);
    });
    list.sort((a, b) => {
      if (matchSort === "games") return b.matches - a.matches;
      if (matchSort === "weak") return (a.winRate ?? 50) - (b.winRate ?? 50);
      return (b.winRate ?? 50) - (a.winRate ?? 50);
    });

    return {
      strongVs: sortedBest.slice(0, 3),
      weakVs: sortedWorst.slice(0, 3),
      filteredMatchups: list,
    };
  }, [build, catalog.champions, matchSearch, matchSort]);

  const maxOrder = useMemo(
    () => (build ? computeMaxOrder(build.skillOrder) : (["Q", "W", "E"] as SkillKey[])),
    [build],
  );

  // Analytics core sets filtered by selected item count (2/3/4/5)
  const analyticsSets = useMemo(() => {
    if (!build) return [];
    const exact = build.analytics.coreSets.filter((s) => s.items.length === setSize);
    if (exact.length > 0) return exact.slice(0, 8);
    return build.analytics.coreSets.slice(0, 8);
  }, [build, setSize]);

  const handleImportRunes = async () => {
    setImporting(true);
    try {
      const message = await commands.importChampionRunes(championId, mode, role);
      setSynced(true);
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
      playSyncSuccess();
      onToast(message);
    } catch (err) {
      onToast(`Spell import failed: ${String(err)}`);
    } finally {
      setImportingSpells(false);
    }
  };

  const showItemTooltip = (e: React.MouseEvent, itemId: ItemId) => {
    const info = catalog.items.get(itemId);
    if (!info) return;
    tooltip.show(e, {
      title: info.name,
      subtitle: info.gold ? `${fmtInt(info.gold)}g` : "Item",
      description: info.plaintext || undefined,
      iconUrl: info.iconUrl,
    });
  };

  const renderItemTile = (itemId: ItemId, mini = false) => {
    const info = catalog.items.get(itemId);
    const isRelated = hoveredItemId !== null && hoveredItemId === itemId;
    return (
      <button
        key={itemId}
        type="button"
        className={`bv-game ${mini ? "bv-mini" : ""} ${isRelated ? "bv-related" : ""}`}
        aria-label={info?.name ?? `Item ${itemId}`}
        onMouseEnter={(e) => {
          setHoveredItemId(itemId);
          showItemTooltip(e, itemId);
        }}
        onMouseMove={tooltip.move}
        onMouseLeave={() => {
          setHoveredItemId(null);
          tooltip.hide();
        }}
      >
        {info?.iconUrl && <img src={info.iconUrl} alt="" draggable={false} loading="lazy" />}
      </button>
    );
  };

  const hasAugments = Boolean(build && build.augments.length > 0);
  const keystoneInfo = catalog.runes.get(activePerks[0]);
  const displayWr = activeChoice?.winRate ?? build?.winRate ?? 50;
  const totalGames = build?.analytics.totalGames ?? 0;

  return (
    <div ref={stageRef} className="bv-stage">
      <section
        className="bv-app"
        style={{ "--bv-ink": regionProfile.accent } as CSSProperties}
        aria-label={`${champ?.name ?? "Champion"} Builds`}
      >
        {/* Widescreen 13-Runeterra-Region Side Scenery */}
        <canvas
          ref={westCanvasRef}
          className="bv-scenery bv-scenery-west"
          aria-hidden="true"
        />
        <canvas
          ref={eastCanvasRef}
          className="bv-scenery bv-scenery-east"
          aria-hidden="true"
        />

        <div
          ref={centerRef}
          className="bv-center"
          onScroll={() => tooltip.hide()}
        >
          {/* HERO HEADER */}
          <header className="bv-hero">
            {splashUrl && !splashRendered && (
              <div
                className="bv-splash-fallback"
                style={{ backgroundImage: `url('${splashUrl}')` }}
                aria-hidden="true"
              />
            )}
            <canvas
              ref={splashCanvasRef}
              className="bv-splash"
              aria-hidden="true"
            />

            <div className="bv-topbar">
              <button
                type="button"
                onClick={() => {
                  playUiTick();
                  onBack();
                }}
                title="Back to Tier List"
              >
                <ArrowLeft className="h-3.5 w-3.5" />
                <span>Tier List</span>
              </button>

              <button
                type="button"
                onClick={() => {
                  playUiTick();
                  setModeMenuOpen(true);
                }}
              >
                <ModeIcon mode={mode} />
                <span>{modeLabel(mode)}</span>
                <ChevronDown className="h-3.5 w-3.5 text-[#a1a1aa]" />
              </button>

              {isRanked && (
                <span className="bv-rank">
                  <img src={EMERALD_CREST} alt="" draggable={false} />
                  <span>Emerald+</span>
                </span>
              )}

              <span className="bv-patch">
                Patch <strong>{build?.patch ?? catalog.patch}</strong>
              </span>

              <span className="bv-region-pill">{regionProfile.region}</span>
            </div>

            <div className="flex items-center gap-3">
              <button
                type="button"
                className="bv-identity"
                title="Switch champion · Ctrl+K"
                onClick={() => {
                  playUiTick();
                  setSwitcherOpen(true);
                }}
              >
                <span className="bv-portrait">
                  {champ?.iconUrl && (
                    <img src={champ.iconUrl} alt="" draggable={false} />
                  )}
                </span>
                <span>
                  <span className="bv-name">
                    {champ?.name ?? `#${championId}`}
                    <ChevronDown className="bv-name-chevron h-5 w-5 text-[#a1a1aa]" />
                  </span>
                  <span className="bv-subtitle">
                    {isRanked && (build?.role ?? role) ? (
                      <>
                        <RoleIcon
                          role={(build?.role ?? role)!}
                          className="h-4 w-4 text-[#f4f4f6]"
                        />
                        <span>{roleLabel((build?.role ?? role)!)}</span>
                      </>
                    ) : (
                      <>
                        <ModeIcon mode={mode} className="h-3.5 w-3.5 text-[#f4f4f6]" />
                        <span>{modeLabel(mode)}</span>
                      </>
                    )}
                    {champ?.title && (
                      <>
                        <i />
                        <span>{champ.title}</span>
                      </>
                    )}
                  </span>
                </span>
              </button>

              {onTogglePin && (
                <button
                  type="button"
                  onClick={() => {
                    playUiTick();
                    onTogglePin();
                  }}
                  aria-pressed={isPinned}
                  title={isPinned ? "Unpin champion" : "Pin champion to bottom bar"}
                  className={`flex h-8 w-8 items-center justify-center rounded-lg border transition-colors ${
                    isPinned
                      ? "border-[var(--bv-tint)] bg-[var(--bv-haze)] text-[var(--bv-ink)]"
                      : "border-white/[0.1] bg-[#14151c]/80 text-[#a1a1aa] hover:border-white/25 hover:text-white"
                  }`}
                >
                  {isPinned ? <PinOff className="h-4 w-4" /> : <Pin className="h-4 w-4" />}
                </button>
              )}
            </div>

            <div className="bv-stats">
              <div>
                <strong>{fmtPct(displayWr)}</strong>
                <span>Win rate</span>
              </div>
              <div>
                <strong>{fmtPct(build?.pickRate)}</strong>
                <span>Pick rate</span>
              </div>
              <div>
                <strong>{totalGames > 0 ? fmtInt(totalGames) : "—"}</strong>
                <span>Matches</span>
              </div>
            </div>
          </header>

          {/* NAV BAR */}
          <nav className="bv-nav" aria-label="Build sections">
            <div className="bv-tabs">
              <button
                type="button"
                aria-pressed={tab === "overview"}
                onClick={() => {
                  if (tab !== "overview") playUiTick();
                  setTab("overview");
                }}
              >
                <Layers className="h-4 w-4" />
                <span>Overview</span>
              </button>

              <button
                type="button"
                aria-pressed={tab === "items"}
                onClick={() => {
                  if (tab !== "items") playUiTick();
                  setTab("items");
                }}
              >
                <Box className="h-4 w-4" />
                <span>Items</span>
              </button>

              {isRanked && (
                <button
                  type="button"
                  aria-pressed={tab === "matchups"}
                  onClick={() => {
                    if (tab !== "matchups") playUiTick();
                    setTab("matchups");
                  }}
                >
                  <Swords className="h-4 w-4" />
                  <span>Matchups</span>
                </button>
              )}

              {hasAugments && (
                <button
                  type="button"
                  aria-pressed={tab === "augments"}
                  onClick={() => {
                    if (tab !== "augments") playUiTick();
                    setTab("augments");
                  }}
                >
                  <Sparkles className="h-4 w-4" />
                  <span>Augments</span>
                </button>
              )}
            </div>

            <div className="bv-action">
              {build && (
                <button
                  type="button"
                  className="bv-spells"
                  disabled={importingSpells}
                  title="Import summoner spells to LoL client"
                  onClick={() => void handleImportSpells()}
                >
                  {build.summonerSpells.map((sid, idx) => {
                    const spell = catalog.spells.get(sid);
                    return (
                      <span
                        key={`${sid}-${idx}`}
                        className="bv-game"
                        onMouseEnter={(e) => {
                          if (!spell) return;
                          tooltip.show(e, {
                            title: spell.name,
                            subtitle: `Summoner Spell (${idx === 0 ? "D" : "F"})`,
                            description: "Click to import summoner spells to LoL client",
                            iconUrl: spell.iconUrl,
                          });
                        }}
                        onMouseMove={tooltip.move}
                        onMouseLeave={tooltip.hide}
                      >
                        {spell?.iconUrl && (
                          <img src={spell.iconUrl} alt="" draggable={false} />
                        )}
                        <small>{idx === 0 ? "D" : "F"}</small>
                      </span>
                    );
                  })}
                </button>
              )}

              <button
                type="button"
                className={`bv-sync ${synced ? "bv-done" : ""}`}
                disabled={importing || !build}
                onClick={() => void handleImportRunes()}
              >
                {synced ? (
                  <Check className="h-3.5 w-3.5" />
                ) : (
                  <Download className="h-3.5 w-3.5" />
                )}
                <span>
                  {importing ? "Syncing…" : synced ? "Synced" : "Sync runes"}
                </span>
              </button>
            </div>
          </nav>

          {/* MAIN CONTENT */}
          <div className="bv-content">
            {loading || !build ? (
              <div className="py-20 text-center text-xs text-[#71717a]">
                Loading build…
              </div>
            ) : tab === "overview" ? (
              <>
                {/* 3 Build Choice Cards */}
                {buildChoices.length > 0 && (
                  <div className="bv-choices" role="group" aria-label="Choose a build">
                    {buildChoices.map((choice, idx) => {
                      const active = selectedChoiceIdx === idx;
                      return (
                        <button
                          key={choice.id}
                          type="button"
                          className="bv-choice"
                          aria-pressed={active}
                          onClick={() => {
                            if (!active) playBuildSelect();
                            setSelectedChoiceIdx(idx);
                          }}
                        >
                          <span className="bv-choicename">
                            {choice.icon === "star" ? (
                              <Sparkles className="h-3.5 w-3.5" />
                            ) : choice.icon === "trend" ? (
                              <TrendingUp className="h-3.5 w-3.5" />
                            ) : (
                              <Flame className="h-3.5 w-3.5" />
                            )}
                            <span>{choice.label}</span>
                            <i />
                          </span>
                          <span className="bv-summary">
                            <span className="bv-core">
                              {choice.items.slice(0, 3).map((id) => {
                                const info = catalog.items.get(id);
                                return (
                                  <span
                                    key={id}
                                    className="bv-game bv-mini"
                                    onMouseEnter={(e) => showItemTooltip(e, id)}
                                    onMouseMove={tooltip.move}
                                    onMouseLeave={tooltip.hide}
                                  >
                                    {info?.iconUrl && (
                                      <img src={info.iconUrl} alt="" draggable={false} />
                                    )}
                                  </span>
                                );
                              })}
                            </span>
                            <span className="bv-fig">
                              <b>{fmtPct(choice.winRate)}</b>
                              <small>{fmtCompactGames(choice.games)} games</small>
                            </span>
                          </span>
                        </button>
                      );
                    })}
                  </div>
                )}

                {/* Main Build Split: Runes | Item Path + Skill Order */}
                <div className="bv-mainbuild">
                  {/* Interactive Runes */}
                  <section className="bv-runes">
                    <div className="bv-secthead">
                      <h2>Runes</h2>
                      {runesDirty ? (
                        <button
                          type="button"
                          className="bv-smalllink"
                          onClick={() => {
                            playUiTick();
                            setCustomPerks(null);
                            setSynced(false);
                          }}
                        >
                          <RotateCcw className="h-3.5 w-3.5" />
                          <span>Reset</span>
                        </button>
                      ) : (
                        <span className="bv-perk">
                          {keystoneInfo?.name ?? build.runes.name}
                        </span>
                      )}
                    </div>

                    {runeTrees && (
                      <div className="bv-trees">
                        {/* Primary Tree */}
                        <div
                          className="bv-tree"
                          style={
                            {
                              "--runecolor":
                                STYLE_META[runeTrees.primaryId]?.color ?? "#e6b968",
                            } as CSSProperties
                          }
                        >
                          <strong>
                            {STYLE_META[runeTrees.primaryId]?.icon && (
                              <img
                                src={STYLE_META[runeTrees.primaryId].icon}
                                alt=""
                                draggable={false}
                              />
                            )}
                            <span>{STYLE_META[runeTrees.primaryId]?.name ?? "Primary"}</span>
                          </strong>

                          {/* Keystones */}
                          <div
                            className={`bv-runerow bv-keystone ${
                              runeTrees.primary.keystones.length >= 4 ? "bv-four" : ""
                            }`}
                          >
                            {runeTrees.primary.keystones.map((r) => {
                              const selected = activePerks[0] === r.id;
                              return (
                                <button
                                  key={r.id}
                                  type="button"
                                  aria-label={r.name}
                                  aria-pressed={selected}
                                  onClick={() => handleToggleRune(r.id, 0, false)}
                                  onMouseEnter={(e) =>
                                    tooltip.show(e, {
                                      title: r.name,
                                      subtitle: `${STYLE_META[runeTrees.primaryId]?.name ?? "Keystone"}`,
                                      description: r.shortDesc,
                                      iconUrl: r.iconUrl,
                                    })
                                  }
                                  onMouseMove={tooltip.move}
                                  onMouseLeave={tooltip.hide}
                                >
                                  <img src={r.iconUrl} alt="" draggable={false} />
                                </button>
                              );
                            })}
                          </div>

                          {/* Primary Minor Tiers */}
                          {runeTrees.primary.tiers.slice(0, 3).map((tier, tIdx) => (
                            <div key={tIdx} className="bv-runerow">
                              {tier.map((r) => {
                                const selected = activePerks[tIdx + 1] === r.id;
                                return (
                                  <button
                                    key={r.id}
                                    type="button"
                                    aria-label={r.name}
                                    aria-pressed={selected}
                                    onClick={() => handleToggleRune(r.id, tIdx + 1, false)}
                                    onMouseEnter={(e) =>
                                      tooltip.show(e, {
                                        title: r.name,
                                        subtitle: STYLE_META[runeTrees.primaryId]?.name,
                                        description: r.shortDesc,
                                        iconUrl: r.iconUrl,
                                      })
                                    }
                                    onMouseMove={tooltip.move}
                                    onMouseLeave={tooltip.hide}
                                  >
                                    <img src={r.iconUrl} alt="" draggable={false} />
                                  </button>
                                );
                              })}
                            </div>
                          ))}
                        </div>

                        {/* Secondary Tree + Stat Shards */}
                        <div
                          className="bv-tree"
                          style={
                            {
                              "--runecolor":
                                STYLE_META[runeTrees.subId]?.color ?? "#72d999",
                            } as CSSProperties
                          }
                        >
                          <strong>
                            {STYLE_META[runeTrees.subId]?.icon && (
                              <img
                                src={STYLE_META[runeTrees.subId].icon}
                                alt=""
                                draggable={false}
                              />
                            )}
                            <span>{STYLE_META[runeTrees.subId]?.name ?? "Secondary"}</span>
                          </strong>

                          {runeTrees.secondary.tiers.slice(0, 3).map((tier, tIdx) => (
                            <div key={tIdx} className="bv-runerow">
                              {tier.map((r) => {
                                const selected =
                                  activePerks[4] === r.id || activePerks[5] === r.id;
                                return (
                                  <button
                                    key={r.id}
                                    type="button"
                                    aria-label={r.name}
                                    aria-pressed={selected}
                                    onClick={() => handleToggleRune(r.id, tIdx, true)}
                                    onMouseEnter={(e) =>
                                      tooltip.show(e, {
                                        title: r.name,
                                        subtitle: STYLE_META[runeTrees.subId]?.name,
                                        description: r.shortDesc,
                                        iconUrl: r.iconUrl,
                                      })
                                    }
                                    onMouseMove={tooltip.move}
                                    onMouseLeave={tooltip.hide}
                                  >
                                    <img src={r.iconUrl} alt="" draggable={false} />
                                  </button>
                                );
                              })}
                            </div>
                          ))}

                          {/* Stat Shards */}
                          <div className="bv-shards">
                            {SHARD_ROWS.map((row, rowIdx) => {
                              const shardId = activePerks[6 + rowIdx] ?? row[0].id;
                              const shardMeta =
                                row.find((s) => s.id === shardId) ?? row[0];
                              const shardInfo = catalog.runes.get(shardId);
                              return (
                                <button
                                  key={rowIdx}
                                  type="button"
                                  aria-label={`Change ${shardMeta.label}`}
                                  onClick={() => handleCycleShard(rowIdx)}
                                  onMouseEnter={(e) =>
                                    tooltip.show(e, {
                                      title: shardInfo?.name ?? shardMeta.label,
                                      subtitle: "Stat shard · Click to cycle",
                                      description: shardInfo?.shortDesc ?? shardMeta.label,
                                      iconUrl: shardInfo?.iconUrl,
                                    })
                                  }
                                  onMouseMove={tooltip.move}
                                  onMouseLeave={tooltip.hide}
                                >
                                  {shardInfo?.iconUrl ? (
                                    <img
                                      src={shardInfo.iconUrl}
                                      alt=""
                                      draggable={false}
                                    />
                                  ) : (
                                    <span>{shardMeta.short}</span>
                                  )}
                                </button>
                              );
                            })}
                          </div>
                        </div>
                      </div>
                    )}
                  </section>

                  {/* Right Column: Item Path + Skill Order */}
                  <div className="bv-rightcol">
                    <section>
                      <div className="bv-secthead">
                        <h2>Item path</h2>
                        <button
                          type="button"
                          className="bv-smalllink"
                          onClick={() => {
                            playUiTick();
                            setTab("items");
                          }}
                        >
                          <span>Compare</span>
                          <ArrowRight className="h-3.5 w-3.5" />
                        </button>
                      </div>

                      <div className="bv-route">
                        {itemRoute.starter.length > 0 && (
                          <>
                            <div className="bv-stop bv-starter">
                              <div>
                                {itemRoute.starter.slice(0, 2).map((id) =>
                                  renderItemTile(id),
                                )}
                              </div>
                              <small>Start</small>
                            </div>
                            <ChevronRight className="bv-route-arrow" />
                          </>
                        )}

                        {itemRoute.stops.map((stop, idx) => (
                          <div key={`${stop.id}-${idx}`} className="contents">
                            <div className="bv-stop">
                              {renderItemTile(stop.id)}
                              <small>{stop.label}</small>
                            </div>
                            {idx < itemRoute.stops.length - 1 && (
                              <ChevronRight className="bv-route-arrow" />
                            )}
                          </div>
                        ))}
                      </div>

                      {itemRoute.situational.length > 0 && (
                        <div className="bv-optional">
                          <span>Situational</span>
                          {itemRoute.situational.map((id) => {
                            const info = catalog.items.get(id);
                            return (
                              <button
                                key={id}
                                type="button"
                                className="bv-option"
                                onMouseEnter={(e) => showItemTooltip(e, id)}
                                onMouseMove={tooltip.move}
                                onMouseLeave={tooltip.hide}
                              >
                                <span className="bv-game">
                                  {info?.iconUrl && (
                                    <img src={info.iconUrl} alt="" draggable={false} />
                                  )}
                                </span>
                                <span>{info?.name.split(" ").slice(0, 2).join(" ") ?? id}</span>
                              </button>
                            );
                          })}
                        </div>
                      )}
                    </section>

                    {/* Skill Order 18-level Matrix */}
                    <section className="bv-ability">
                      <div className="bv-secthead">
                        <h2>Skill order</h2>
                        <span className="bv-max">
                          {maxOrder.map((k, idx) => (
                            <span key={k} className="inline-flex items-center gap-1">
                              <b>{k}</b>
                              {idx < maxOrder.length - 1 && (
                                <ChevronRight className="h-3.5 w-3.5 text-[#646471]" />
                              )}
                            </span>
                          ))}
                        </span>
                      </div>

                      <div
                        className="bv-skillmap"
                        onMouseLeave={() => setHoveredLevel(null)}
                      >
                        <i />
                        {Array.from({ length: 18 }, (_, i) => {
                          const isUlt = build.skillOrder[i] === "R";
                          return (
                            <span
                              key={i}
                              onMouseEnter={() => setHoveredLevel(i)}
                              className={`bv-level ${isUlt ? "bv-ult" : ""} ${
                                hoveredLevel === i ? "bv-lit" : ""
                              }`}
                            >
                              {i + 1}
                            </span>
                          );
                        })}

                        {SKILL_ROWS.map((skillKey) => (
                          <div key={skillKey} className="contents">
                            <AbilityIcon
                              champKey={champ?.key}
                              patch={build.patch || catalog.patch}
                              skill={skillKey}
                            />
                            {Array.from({ length: 18 }, (_, lvl) => {
                              const picked = build.skillOrder[lvl] === skillKey;
                              return (
                                <span
                                  key={lvl}
                                  onMouseEnter={() => setHoveredLevel(lvl)}
                                  className={`bv-cell ${
                                    picked ? `bv-point bv-${skillKey}` : ""
                                  } ${hoveredLevel === lvl ? "bv-lit" : ""}`}
                                >
                                  {picked ? skillKey : ""}
                                </span>
                              );
                            })}
                          </div>
                        ))}
                      </div>
                    </section>
                  </div>
                </div>

                {/* Lane Matchups Summary (Ranked Solo) */}
                {isRanked && build.matchups.length > 0 && (
                  <section className="bv-opps">
                    <div className="bv-secthead">
                      <h2>Lane matchups</h2>
                      <button
                        type="button"
                        className="bv-smalllink"
                        onClick={() => {
                          playUiTick();
                          setTab("matchups");
                        }}
                      >
                        <span>View all</span>
                        <ArrowRight className="h-3.5 w-3.5" />
                      </button>
                    </div>

                    <div className="bv-versus">
                      {[
                        { title: "Strong against", list: strongVs },
                        { title: "Weak against", list: weakVs },
                      ].map((col) => (
                        <div key={col.title}>
                          <h3>{col.title}</h3>
                          {col.list.map((m) => {
                            const opp = catalog.champions.get(m.opponentId);
                            const delta = m.delta ?? 0;
                            const isBad = delta < 0;
                            return (
                              <button
                                key={m.opponentId}
                                type="button"
                                className={`bv-opponent ${isBad ? "bv-bad" : ""}`}
                                onClick={() => {
                                  playUiTick();
                                  setDuelMatchup(m);
                                }}
                              >
                                <span className="bv-portrait">
                                  {opp?.iconUrl && (
                                    <img src={opp.iconUrl} alt="" draggable={false} />
                                  )}
                                </span>
                                <strong>{opp?.name ?? `#${m.opponentId}`}</strong>
                                <span className="bv-bar">
                                  <i
                                    style={{
                                      width: `${Math.min(100, Math.abs(delta) * 20)}%`,
                                    }}
                                  />
                                </span>
                                <span className="bv-delta">
                                  {delta > 0 ? "+" : ""}
                                  {delta.toFixed(1)}
                                </span>
                                <b>{fmtPct(m.winRate)}</b>
                                <ChevronRight className="h-3.5 w-3.5 text-[#71717a]" />
                              </button>
                            );
                          })}
                        </div>
                      ))}
                    </div>
                  </section>
                )}
              </>
            ) : tab === "items" ? (
              /* ITEMS & SETS ANALYTICS TAB */
              <div className="bv-analytics">
                <div className="bv-secthead">
                  <h2>Core item sets</h2>
                  <div className="bv-countselector">
                    <span>Items</span>
                    {([2, 3, 4, 5] as SetSizeTab[]).map((k) => (
                      <button
                        key={k}
                        type="button"
                        aria-pressed={setSize === k}
                        onClick={() => {
                          playUiTick();
                          setSetSize(k);
                        }}
                      >
                        {k}
                      </button>
                    ))}
                  </div>
                </div>

                <div className="bv-statrow bv-cap">
                  <span>Item order</span>
                  <span>Win rate</span>
                  <span>Pick rate</span>
                  <span className="bv-ns">Games</span>
                  <span />
                </div>

                {analyticsSets.length === 0 ? (
                  <div className="py-12 text-center text-xs text-[#71717a]">
                    No item set statistics available for this mode.
                  </div>
                ) : (
                  analyticsSets.map((set, idx) => {
                    const pickPct =
                      totalGames > 0 ? (set.games * 100) / totalGames : set.pickRate ?? 0;
                    const isCurrent = idx === selectedChoiceIdx;
                    return (
                      <div
                        key={idx}
                        className={`bv-comb bv-statrow ${isCurrent ? "bv-current" : ""}`}
                      >
                        <div className="text-left">
                          {idx < buildChoices.length && (
                            <button
                              type="button"
                              className="bv-apply"
                              aria-pressed={isCurrent}
                              onClick={() => {
                                playBuildSelect();
                                setSelectedChoiceIdx(idx);
                                setTab("overview");
                              }}
                            >
                              {idx === 0 ? (
                                <Sparkles className="h-3.5 w-3.5" />
                              ) : idx === 1 ? (
                                <TrendingUp className="h-3.5 w-3.5" />
                              ) : (
                                <Flame className="h-3.5 w-3.5" />
                              )}
                              <span>{buildChoices[idx].label}</span>
                            </button>
                          )}
                          <div className="bv-core">
                            {set.items.map((it, iIdx) => (
                              <div key={`${it.itemId}-${iIdx}`} className="contents">
                                {renderItemTile(it.itemId)}
                                {iIdx < set.items.length - 1 && (
                                  <ChevronRight className="h-3 w-3 text-[#71717a]" />
                                )}
                              </div>
                            ))}
                          </div>
                        </div>

                        <b className="bv-metric">{fmtPct(set.winRate)}</b>

                        <span className="bv-rate">
                          {fmtPct(pickPct)}
                          <span className="bv-tinytrack">
                            <span style={{ width: `${Math.min(100, pickPct)}%` }} />
                          </span>
                        </span>

                        <span className="bv-ns">{fmtInt(set.games)}</span>

                        {idx < buildChoices.length ? (
                          <button
                            type="button"
                            className="flex justify-center text-[#a1a1aa] hover:text-white"
                            aria-label="Use build"
                            onClick={() => {
                              playBuildSelect();
                              setSelectedChoiceIdx(idx);
                              setTab("overview");
                            }}
                          >
                            <ChevronRight className="h-4 w-4" />
                          </button>
                        ) : (
                          <span />
                        )}
                      </div>
                    );
                  })
                )}

                {/* Boots & Starting Items */}
                <div className="bv-smalldata">
                  <div>
                    <h2>Boots</h2>
                    {build.analytics.boots
                      .filter((b): b is typeof b & { itemId: ItemId } => b.itemId !== null)
                      .slice(0, 4)
                      .map((b) => {
                        const info = catalog.items.get(b.itemId);
                        const pickPct =
                          totalGames > 0 ? (b.games * 100) / totalGames : b.pickRate ?? 0;
                        return (
                          <div key={b.itemId} className="bv-minorline">
                            {renderItemTile(b.itemId)}
                            <div className="bv-short">
                              <strong>{info?.name ?? `#${b.itemId}`}</strong>
                              <small>{fmtInt(b.games)} games</small>
                            </div>
                            <span className="bv-icount">{fmtPct(pickPct)} pick</span>
                            <strong className="bv-metric">{fmtPct(b.winRate)}</strong>
                          </div>
                        );
                      })}
                  </div>

                  <div>
                    <h2>Starting items</h2>
                    {build.analytics.startingSets.slice(0, 4).map((st, idx) => {
                      const firstItem = catalog.items.get(st.items[0]?.itemId);
                      const pickPct =
                        totalGames > 0 ? (st.games * 100) / totalGames : st.pickRate ?? 0;
                      return (
                        <div key={idx} className="bv-minorline">
                          <div className="bv-core">
                            {st.items.slice(0, 2).map((it, i) => (
                              <div key={`${it.itemId}-${i}`}>
                                {renderItemTile(it.itemId)}
                              </div>
                            ))}
                          </div>
                          <div className="bv-short">
                            <strong>{firstItem?.name ?? "Starter Set"}</strong>
                            <small>{fmtInt(st.games)} games</small>
                          </div>
                          <span className="bv-icount">{fmtPct(pickPct)} pick</span>
                          <strong className="bv-metric">{fmtPct(st.winRate)}</strong>
                        </div>
                      );
                    })}
                  </div>
                </div>

                {/* Situational Items */}
                {build.items.situational.length > 0 && (
                  <div className="bv-late">
                    <h2>Situational items</h2>
                    <div className="bv-extras">
                      {build.items.situational.map((id) => {
                        const info = catalog.items.get(id);
                        return (
                          <button
                            key={id}
                            type="button"
                            className="bv-extra"
                            onMouseEnter={(e) => {
                              setHoveredItemId(id);
                              showItemTooltip(e, id);
                            }}
                            onMouseMove={tooltip.move}
                            onMouseLeave={() => {
                              setHoveredItemId(null);
                              tooltip.hide();
                            }}
                          >
                            <span className="bv-game bv-mini">
                              {info?.iconUrl && (
                                <img src={info.iconUrl} alt="" draggable={false} />
                              )}
                            </span>
                            <span className="bv-short">
                              <strong>{info?.name ?? `#${id}`}</strong>
                              <small>{info?.gold ? `${fmtInt(info.gold)}g` : "Situational"}</small>
                            </span>
                          </button>
                        );
                      })}
                    </div>
                  </div>
                )}
              </div>
            ) : tab === "matchups" ? (
              /* MATCHUPS TAB */
              <div className="bv-analytics">
                <div className="bv-secthead">
                  <h2>Lane matchups</h2>
                  <div className="bv-lookup">
                    <Search className="h-3.5 w-3.5" />
                    <input
                      type="text"
                      value={matchSearch}
                      onChange={(e) => setMatchSearch(e.target.value)}
                      placeholder="Find opponent"
                      aria-label="Find opponent"
                    />
                    {matchSearch && (
                      <button
                        type="button"
                        onClick={() => setMatchSearch("")}
                        aria-label="Clear search"
                      >
                        <X className="h-3.5 w-3.5" />
                      </button>
                    )}
                  </div>
                </div>

                <div className="bv-matchfilters">
                  {(
                    [
                      ["strong", "Strongest"],
                      ["weak", "Weakest"],
                      ["games", "Most played"],
                    ] as Array<[MatchupSort, string]>
                  ).map(([key, label]) => (
                    <button
                      key={key}
                      type="button"
                      aria-pressed={matchSort === key}
                      onClick={() => {
                        playUiTick();
                        setMatchSort(key);
                      }}
                    >
                      {label}
                    </button>
                  ))}
                </div>

                <div className="bv-mrow bv-cap">
                  <span>Champion</span>
                  <span className="bv-axis">vs. {fmtPct(build.winRate)} avg.</span>
                  <span>Win rate</span>
                  <span>Δ pp</span>
                  <span className="bv-ns">Games</span>
                  <span />
                </div>

                {filteredMatchups.length === 0 ? (
                  <div className="py-16 text-center text-xs text-[#a1a1aa]">
                    No matchups found.{" "}
                    {matchSearch && (
                      <button
                        type="button"
                        className="ml-2 font-semibold text-[var(--bv-ink)]"
                        onClick={() => setMatchSearch("")}
                      >
                        Clear search
                      </button>
                    )}
                  </div>
                ) : (
                  filteredMatchups.map((m) => {
                    const opp = catalog.champions.get(m.opponentId);
                    const delta = m.delta ?? 0;
                    const neg = delta < 0;
                    return (
                      <button
                        key={m.opponentId}
                        type="button"
                        className={`bv-rival bv-mrow ${neg ? "bv-negative" : ""}`}
                        onClick={() => {
                          playUiTick();
                          setDuelMatchup(m);
                        }}
                      >
                        <span className="bv-rowname">
                          <span className="bv-portrait">
                            {opp?.iconUrl && (
                              <img src={opp.iconUrl} alt="" draggable={false} />
                            )}
                          </span>
                          <b>{opp?.name ?? `#${m.opponentId}`}</b>
                        </span>

                        <span className="bv-bias">
                          <i className="bv-divider" />
                          <i
                            style={
                              neg
                                ? {
                                    right: "50%",
                                    width: `${Math.min(50, Math.abs(delta) * 10)}%`,
                                  }
                                : {
                                    left: "50%",
                                    width: `${Math.min(50, Math.abs(delta) * 10)}%`,
                                  }
                            }
                          />
                        </span>

                        <span className="bv-metric">{fmtPct(m.winRate)}</span>
                        <span className="bv-delta">
                          {delta >= 0 ? "+" : ""}
                          {delta.toFixed(1)}
                        </span>
                        <span className="bv-ns">{fmtInt(m.matches)}</span>
                        <ChevronRight className="h-3.5 w-3.5 text-[#71717a]" />
                      </button>
                    );
                  })
                )}
              </div>
            ) : (
              /* AUGMENTS TAB (ARAM Mayhem / Arena) */
              <div className="bv-analytics">
                <div className="bv-secthead">
                  <h2>Recommended Augments</h2>
                </div>
                <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
                  {build.augments.map((aug) => {
                    const info = catalog.augments.get(aug.augmentId);
                    return (
                      <div
                        key={aug.augmentId}
                        className="flex items-center gap-3 rounded-xl border border-white/[0.08] bg-[#0e0f14] p-3"
                      >
                        <span className="bv-game">
                          {info?.iconUrl && (
                            <img src={info.iconUrl} alt="" draggable={false} />
                          )}
                        </span>
                        <div className="min-w-0 flex-1">
                          <div className="flex items-center gap-2">
                            <strong className="truncate text-[13px] font-semibold text-[#f4f4f6]">
                              {info?.name ?? `#${aug.augmentId}`}
                            </strong>
                            {info?.rarity && (
                              <span
                                className={`rounded border px-1.5 py-px text-[9.5px] font-bold uppercase ${rarityBadgeClass(
                                  info.rarity,
                                )}`}
                              >
                                {info.rarity}
                              </span>
                            )}
                          </div>
                          {aug.synergyNote && (
                            <p className="mt-0.5 truncate text-[11px] text-[#85858f]">
                              {aug.synergyNote}
                            </p>
                          )}
                        </div>
                        <div className="text-right font-mono">
                          <div className="text-[13px] font-bold text-[#60a5fa]">
                            {fmtPct(aug.winRate)}
                          </div>
                          <div className="text-[10px] text-[#85858f]">
                            {fmtInt(aug.games)} games
                          </div>
                        </div>
                      </div>
                    );
                  })}
                </div>
              </div>
            )}
          </div>

          <footer className="bv-footer">
            <span>
              {champ?.name ?? `#${championId}`} · {modeLabel(mode)}
              {isRanked ? " · Emerald+" : ""} · Patch {build?.patch ?? catalog.patch}
            </span>
            <span>{regionProfile.region}</span>
          </footer>
        </div>

        {/* Mode Selector Modal */}
        {modeMenuOpen && (
          <div
            className="bv-dialog-backdrop"
            onClick={() => setModeMenuOpen(false)}
          >
            <div
              className="bv-dialog-panel"
              role="dialog"
              aria-modal="true"
              onClick={(e) => e.stopPropagation()}
            >
              <div className="bv-secthead mb-4">
                <h2 className="font-display text-[19px] font-bold text-white">
                  Game mode
                </h2>
                <button
                  type="button"
                  className="rounded-md p-1.5 text-[#a1a1aa] hover:bg-[#1c1e28] hover:text-white"
                  onClick={() => setModeMenuOpen(false)}
                >
                  <X className="h-4 w-4" />
                </button>
              </div>
              <div className="space-y-1">
                {MODES.map((m) => (
                  <button
                    key={m}
                    type="button"
                    className="flex w-full items-center gap-3 rounded-lg px-2.5 py-2.5 text-left text-[13px] font-semibold text-[#e4e4e7] hover:bg-[#1c1e28]"
                    onClick={() => {
                      setModeMenuOpen(false);
                      if (mode !== m) {
                        playUiTick();
                        onModeChange(m);
                      }
                    }}
                  >
                    <ModeIcon mode={m} className="h-4 w-4 text-[#a1a1aa]" />
                    <span className="flex-1">{modeLabel(m)}</span>
                    {mode === m ? (
                      <Check className="h-4 w-4 text-[var(--bv-ink)]" />
                    ) : (
                      <ChevronRight className="h-4 w-4 text-[#71717a]" />
                    )}
                  </button>
                ))}
              </div>
            </div>
          </div>
        )}

        {/* Lane Matchup Duel Modal */}
        {duelMatchup && build && (
          <div
            className="bv-dialog-backdrop"
            onClick={() => setDuelMatchup(null)}
          >
            <div
              className="bv-dialog-panel"
              role="dialog"
              aria-modal="true"
              onClick={(e) => e.stopPropagation()}
            >
              {(() => {
                const opp = catalog.champions.get(duelMatchup.opponentId);
                const d = duelMatchup.delta ?? 0;
                return (
                  <>
                    <div className="bv-secthead mb-4">
                      <h2 className="font-display text-[19px] font-bold text-white">
                        Lane matchup
                      </h2>
                      <button
                        type="button"
                        className="rounded-md p-1.5 text-[#a1a1aa] hover:bg-[#1c1e28] hover:text-white"
                        onClick={() => setDuelMatchup(null)}
                      >
                        <X className="h-4 w-4" />
                      </button>
                    </div>

                    <div className="flex items-center justify-between gap-3 font-display text-[20px] font-bold">
                      <span className="bv-portrait" style={{ "--bv-face": "44px" } as CSSProperties}>
                        {champ?.iconUrl && <img src={champ.iconUrl} alt="" draggable={false} />}
                      </span>
                      <span className="text-center">
                        {champ?.name}{" "}
                        <small className="mx-1 font-mono text-xs font-normal text-[#a1a1aa]">
                          vs
                        </small>{" "}
                        {opp?.name ?? `#${duelMatchup.opponentId}`}
                      </span>
                      <span className="bv-portrait" style={{ "--bv-face": "44px" } as CSSProperties}>
                        {opp?.iconUrl && <img src={opp.iconUrl} alt="" draggable={false} />}
                      </span>
                    </div>

                    <div className="my-4 flex items-center justify-evenly border-y border-white/[0.085] py-4 font-mono text-[16px] font-semibold">
                      <div className="text-center">
                        <div className="font-sans text-[11px] font-medium text-[#a1a1aa]">
                          Win rate
                        </div>
                        <div>{fmtPct(duelMatchup.winRate)}</div>
                      </div>
                      <div className="text-center">
                        <div className="font-sans text-[11px] font-medium text-[#a1a1aa]">
                          vs average
                        </div>
                        <div style={{ color: d >= 0 ? "#4ade80" : "#f87171" }}>
                          {d >= 0 ? "+" : ""}
                          {d.toFixed(1)} pp
                        </div>
                      </div>
                      <div className="text-center">
                        <div className="font-sans text-[11px] font-medium text-[#a1a1aa]">
                          Matches
                        </div>
                        <div>{fmtInt(duelMatchup.matches)}</div>
                      </div>
                    </div>

                    <button
                      type="button"
                      className="bv-sync w-full"
                      onClick={() => {
                        playBuildSelect();
                        setDuelMatchup(null);
                        onSelectChampion(duelMatchup.opponentId, build.role ?? role);
                      }}
                    >
                      <span>Open {opp?.name ?? "opponent"} build</span>
                      <ArrowRight className="h-3.5 w-3.5" />
                    </button>
                  </>
                );
              })()}
            </div>
          </div>
        )}
      </section>

      <CommandPalette
        open={switcherOpen}
        catalog={catalog}
        onClose={() => setSwitcherOpen(false)}
        onSelectChampion={(cid) => {
          setSwitcherOpen(false);
          onSelectChampion(cid, role);
        }}
      />

      <GameTooltip state={tooltip.state} />
    </div>
  );
}
