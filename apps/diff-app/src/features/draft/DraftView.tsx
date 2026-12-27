import {
  type CSSProperties,
  type MouseEvent,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import {
  Ban,
  Box,
  Check,
  RotateCcw,
  Search,
  Sparkles,
  Trash2,
  X,
} from "lucide-react";
import {
  commands,
  type ChampionBuild_Serialize,
  type ChampionId,
  type DraftSlot_Serialize,
  type DraftState_Serialize,
  type GameMode,
  type Role,
  type Tier,
  type TierListEntry_Serialize,
} from "../../bindings";
import { CommandPalette } from "../../components/CommandPalette";
import { GameTooltip, useGameTooltip } from "../../components/GameTooltip";
import { RoleIcon } from "../../components/RoleIcon";
import type { CatalogIndex } from "../../lib/catalog";
import {
  champLoadingUrl,
  champSplashUrl,
  fmtDelta,
  fmtPct,
  roleLabel,
} from "../../lib/format";
import { playBuildSelect, playUiTick } from "../../lib/sound";
import { getChampionRegionProfile } from "../champion/championRegions";
import { atmosphere, drawRift } from "../tierlist/riftScene";
import { DraftBuildSheet } from "./DraftBuildSheet";
import { DraftTeamRail } from "./DraftTeamRail";
import {
  createEmptyDraft,
  createSampleDraft,
  TIER_TONES,
} from "./draftHelpers";
import "./draft.css";

interface DraftViewProps {
  catalog: CatalogIndex;
  liveDraft: DraftState_Serialize | null;
  pinnedChampions?: ChampionId[];
  onSelectChampion: (id: ChampionId, role: Role | null, mode: GameMode) => void;
  onToast?: (msg: string) => void;
}

type DraftPhaseTab = "ban" | "pick" | "build";

interface CandidateCard {
  championId: ChampionId;
  tier: Tier;
  delta: number; // In Picks: projected WR delta vs base; In Bans: your WR vs that enemy threat
  threatWinRate?: number;
  inPool: boolean;
  reason: string;
}

type PickerTarget =
  | {
      kind: "slot";
      side: "allies" | "enemies";
      idx: number;
      label: string;
      hasChampion: boolean;
    }
  | {
      kind: "ban";
      side: "allies" | "enemies";
      banIdx: number;
      label: string;
      hasChampion: boolean;
    };

function inferFallbackTier(wr: number | null | undefined): Tier {
  const v = wr ?? 50;
  if (v >= 53.0) return "S+";
  if (v >= 51.6) return "S";
  if (v >= 50.4) return "A";
  if (v >= 49.4) return "B";
  if (v >= 48.5) return "C";
  return "D";
}

function renderTierLetter(tier: Tier) {
  if (tier === "S+") {
    return (
      <>
        S<sup>+</sup>
      </>
    );
  }
  return tier;
}

export function DraftView({
  catalog,
  liveDraft,
  pinnedChampions = [],
  onSelectChampion,
  onToast,
}: DraftViewProps) {
  const tooltip = useGameTooltip();
  const riftCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const seededSampleRef = useRef(false);

  const [draft, setDraft] = useState<DraftState_Serialize>(() =>
    liveDraft ?? (catalog.championList.length > 0 ? createSampleDraft(catalog) : createEmptyDraft()),
  );
  const [analyzed, setAnalyzed] = useState<DraftState_Serialize | null>(null);

  const [phaseTab, setPhaseTab] = useState<DraftPhaseTab>("pick");
  const [scrollTab, setScrollTab] = useState<"top" | "sheet" | "matrix">("top");
  const [localRole, setLocalRole] = useState<Role>("mid");
  const [activeRole, setActiveRole] = useState<Role>("mid");
  const [selectedChampId, setSelectedChampId] = useState<ChampionId | null>(null);
  const [suggestedAllyRole, setSuggestedAllyRole] = useState<Role | null>(null);
  const [searchQuery, setSearchQuery] = useState("");
  const [pickerTarget, setPickerTarget] = useState<PickerTarget | null>(null);

  const [tierEntries, setTierEntries] = useState<TierListEntry_Serialize[]>([]);
  const [activeBuild, setActiveBuild] = useState<ChampionBuild_Serialize | null>(null);
  const [buildLoading, setBuildLoading] = useState(false);

  // Seed realistic sample draft once catalog loads if we're in practice mode and board is still blank
  useEffect(() => {
    if (liveDraft) {
      seededSampleRef.current = true;
      return;
    }
    if (!seededSampleRef.current && catalog.championList.length > 0) {
      seededSampleRef.current = true;
      setDraft((prev) => {
        const hasAny =
          prev.allies.some((s) => s.championId != null) ||
          prev.enemies.some((s) => s.championId != null);
        return hasAny ? prev : createSampleDraft(catalog);
      });
    }
  }, [catalog, liveDraft]);

  // Sync with live LCU draft when active
  useEffect(() => {
    if (!liveDraft) return;
    setDraft(liveDraft);
    const localSlot = liveDraft.allies.find((s) => s.isLocalPlayer);
    if (localSlot?.assignedRole) {
      setLocalRole(localSlot.assignedRole);
      setActiveRole(localSlot.assignedRole);
    }
    if (liveDraft.localChampion != null) {
      setSelectedChampId(liveDraft.localChampion);
    }
  }, [liveDraft]);

  // Analyze current draft for activeRole via Rust DraftEngine
  useEffect(() => {
    let active = true;
    commands
      .analyzeDraft(draft, activeRole)
      .then((res) => {
        if (active) setAnalyzed(res);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [draft, activeRole]);

  // Fetch real Tier List entries for activeRole to get accurate Tier marks & ban candidates
  useEffect(() => {
    let active = true;
    commands
      .getTierList({
        mode: draft.mode,
        role: draft.mode === "rankedSolo" || draft.mode === "normal" ? activeRole : null,
        rank: "emeraldPlus",
        search: null,
      })
      .then((list) => {
        if (active) setTierEntries(list);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [draft.mode, activeRole]);

  const tierMap = useMemo(() => {
    const map = new Map<ChampionId, TierListEntry_Serialize>();
    for (const e of tierEntries) {
      if (!map.has(e.championId)) map.set(e.championId, e);
    }
    return map;
  }, [tierEntries]);

  const pinnedSet = useMemo(() => new Set(pinnedChampions), [pinnedChampions]);

  const view = analyzed ?? draft;
  const hasAnyLocked =
    draft.allies.some((s) => s.championId != null) ||
    draft.enemies.some((s) => s.championId != null);
  const baseWinProb = hasAnyLocked ? (view.winProbability ?? 50) : 50;

  const activeSlotIdx = useMemo(() => {
    const idx = draft.allies.findIndex((s) => s.assignedRole === activeRole);
    return idx >= 0 ? idx : 0;
  }, [draft.allies, activeRole]);

  const activeAllySlot = draft.allies[activeSlotIdx] ?? null;
  const enemyLaneSlot = draft.enemies[activeSlotIdx] ?? null;
  const enemyLaneChamp =
    enemyLaneSlot?.championId != null
      ? catalog.champions.get(enemyLaneSlot.championId) ?? null
      : null;

  const helpingAlly = activeRole !== localRole;
  const quickAllyRole = useMemo<Role>(() => {
    const openOther = draft.allies.find(
      (s) => s.assignedRole && s.assignedRole !== localRole && s.championId == null,
    )?.assignedRole;
    if (openOther) return openOther;
    return localRole === "support" ? "mid" : "support";
  }, [draft.allies, localRole]);

  const localSlotChampion = useMemo(() => {
    const s = draft.allies.find((x) => x.assignedRole === localRole || x.isLocalPlayer);
    return s?.championId ?? draft.localChampion ?? null;
  }, [draft.allies, draft.localChampion, localRole]);

  // Build Pick & Ban candidate lists grounded in real role TierList + DraftEngine tactical reasons
  const pickCandidates = useMemo<CandidateCard[]>(() => {
    const unavailable = new Set<ChampionId>([
      ...draft.allies.map((s) => s.championId).filter((x): x is ChampionId => x != null),
      ...draft.enemies.map((s) => s.championId).filter((x): x is ChampionId => x != null),
      ...draft.allyBans,
      ...draft.enemyBans,
    ]);

    const recById = new Map(view.recommendations.map((r) => [r.championId, r]));
    const results: CandidateCard[] = [];
    const seen = new Set<ChampionId>();

    // 1. First take DraftEngine recommendations that are verified in this role's tier list
    for (const rec of view.recommendations) {
      if (unavailable.has(rec.championId) || seen.has(rec.championId)) continue;
      if (tierMap.size > 0 && !tierMap.has(rec.championId)) continue;
      const te = tierMap.get(rec.championId);
      const predWr = rec.predictedWinRate ?? te?.winRate ?? 51.0;
      const estDelta = Number(Math.max(-3.0, Math.min(4.2, predWr - 49.8)).toFixed(1));
      seen.add(rec.championId);
      results.push({
        championId: rec.championId,
        tier: te?.tier ?? inferFallbackTier(predWr),
        delta: estDelta,
        inPool: rec.inChampionPool || pinnedSet.has(rec.championId),
        reason:
          rec.reasons.length > 0
            ? rec.reasons.join(" · ")
            : `Strong ${roleLabel(activeRole)} pick (${fmtPct(te?.winRate ?? predWr)} WR).`,
      });
      if (results.length >= 12) break;
    }

    // 2. Fill remaining slots (up to 12) with real top meta picks from this role's tier list
    if (results.length < 12) {
      const sortedTier = [...tierEntries]
        .filter((e) => !unavailable.has(e.championId) && !seen.has(e.championId))
        .sort((a, b) => {
          const pinDiff = (pinnedSet.has(b.championId) ? 1 : 0) - (pinnedSet.has(a.championId) ? 1 : 0);
          if (pinDiff !== 0) return pinDiff;
          const scoreA = (a.winRate ?? 50) + Math.min(3, (a.pickRate ?? 0) * 0.12);
          const scoreB = (b.winRate ?? 50) + Math.min(3, (b.pickRate ?? 0) * 0.12);
          return scoreB - scoreA;
        });

      for (const te of sortedTier) {
        if (results.length >= 12) break;
        const rec = recById.get(te.championId);
        const wr = te.winRate ?? 50.5;
        const estDelta = Number(Math.max(-2.5, Math.min(3.8, (wr - 49.4) * 0.72)).toFixed(1));
        seen.add(te.championId);
        results.push({
          championId: te.championId,
          tier: te.tier,
          delta: estDelta,
          inPool: pinnedSet.has(te.championId),
          reason:
            rec && rec.reasons.length > 0
              ? rec.reasons.join(" · ")
              : `High-impact ${roleLabel(activeRole)} meta pick (${fmtPct(wr)} WR · ${fmtPct(te.pickRate)} pick rate).`,
        });
      }
    }

    // 3. Sort cleanly by descending delta (with pinned pool tiebreak) just like the prototype!
    return results.sort((a, b) => b.delta - a.delta);
  }, [view.recommendations, tierEntries, tierMap, draft, activeRole, pinnedSet]);

  const banCandidates = useMemo<CandidateCard[]>(() => {
    const bannedSet = new Set<ChampionId>([...draft.allyBans, ...draft.enemyBans]);
    const pickedSet = new Set<ChampionId>([
      ...draft.allies.map((s) => s.championId).filter((x): x is ChampionId => x != null),
      ...draft.enemies.map((s) => s.championId).filter((x): x is ChampionId => x != null),
    ]);

    const sorted = [...tierEntries]
      .filter((e) => !bannedSet.has(e.championId) && !pickedSet.has(e.championId))
      .sort((a, b) => {
        const scoreA = (a.banRate ?? 0) * 0.7 + ((a.winRate ?? 50) - 48) * 2.2;
        const scoreB = (b.banRate ?? 0) * 0.7 + ((b.winRate ?? 50) - 48) * 2.2;
        return scoreB - scoreA;
      })
      .slice(0, 12);

    return sorted.map((e) => {
      const threatWr = e.winRate ?? 51.5;
      const yourExpectedWr = Number((100 - threatWr).toFixed(1));
      const cname = catalog.champions.get(e.championId)?.name ?? `#${e.championId}`;
      return {
        championId: e.championId,
        tier: e.tier,
        delta: yourExpectedWr,
        threatWinRate: threatWr,
        inPool: false,
        reason: `${cname} holds ${fmtPct(threatWr)} WR and ${fmtPct(e.banRate)} ban rate in ${roleLabel(activeRole)}.`,
      };
    });
  }, [tierEntries, draft, activeRole, catalog.champions]);

  const activePool = phaseTab === "ban" ? banCandidates : pickCandidates;

  const filteredCards = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    if (!q) return activePool;
    return activePool.filter((c) => {
      const champ = catalog.champions.get(c.championId);
      if (!champ) return false;
      return (
        champ.name.toLowerCase().includes(q) ||
        champ.key.toLowerCase().includes(q) ||
        c.tier.toLowerCase() === q
      );
    });
  }, [activePool, searchQuery, catalog.champions]);

  // Keep selectedChampId valid whenever role/phase/candidates update
  const selectedCard = useMemo(() => {
    if (selectedChampId != null) {
      const found = activePool.find((c) => c.championId === selectedChampId);
      if (found) return found;
    }
    return activePool[0] ?? null;
  }, [activePool, selectedChampId]);

  const effectiveSelectedId = selectedCard?.championId ?? localSlotChampion ?? 103;
  const inspectedChampId =
    phaseTab === "ban"
      ? localSlotChampion ?? pickCandidates[0]?.championId ?? effectiveSelectedId
      : activeAllySlot?.championId != null && selectedChampId == null
      ? activeAllySlot.championId
      : effectiveSelectedId;

  const inspectedChamp = catalog.champions.get(inspectedChampId) ?? null;
  const selectedChamp = catalog.champions.get(effectiveSelectedId) ?? null;

  // Check if selected pick is already locked into the active slot
  const isAlreadyLockedInSlot =
    phaseTab !== "ban" && activeAllySlot?.championId === effectiveSelectedId;

  // Fetch full ChampionBuild for the inspected champion to populate the Build Sheet + Item Explorer
  useEffect(() => {
    if (inspectedChampId == null) return;
    let active = true;
    setBuildLoading(true);
    commands
      .getChampionBuild(inspectedChampId, draft.mode, activeRole)
      .then((b) => {
        if (active) {
          setActiveBuild(b);
          setBuildLoading(false);
        }
      })
      .catch(() => {
        if (active) setBuildLoading(false);
      });
    return () => {
      active = false;
    };
  }, [inspectedChampId, draft.mode, activeRole]);

  // Paint reactive Bayer Rift panorama in the hero win-odds band
  useEffect(() => {
    const cv = riftCanvasRef.current;
    if (!cv) return;
    // Shift lighting subtly between Ban phase (dusk/night), Helping ally (golden hour), and My pick (blue twilight)
    const hour = phaseTab === "ban" ? 21.2 : helpingAlly ? 18.8 : 20.1;
    drawRift(cv, atmosphere(hour));
  }, [phaseTab, helpingAlly]);

  // Region accent color for the inspected champion
  const accentColor = useMemo(() => {
    if (inspectedChamp) {
      return getChampionRegionProfile(inspectedChamp.key, inspectedChamp.tags).accent;
    }
    return helpingAlly ? "#60a5fa" : "#a78bfa";
  }, [inspectedChamp, helpingAlly]);

  // Smooth jump within the center scroll region
  const jumpTo = useCallback((target: "top" | "sheet" | "matrix") => {
    const scroller = scrollRef.current;
    if (!scroller) return;
    const behavior: ScrollBehavior = window.matchMedia("(prefers-reduced-motion: reduce)").matches
      ? "auto"
      : "smooth";
    if (target === "top") {
      scroller.scrollTo({ top: 0, behavior });
      return;
    }
    const el = scroller.querySelector<HTMLElement>(
      target === "sheet" ? "#df-sheet" : "#df-matrix",
    );
    const dock = scroller.querySelector<HTMLElement>(".df-dock");
    if (el) {
      const dockH = dock?.offsetHeight ?? 70;
      scroller.scrollTo({ top: Math.max(0, el.offsetTop - dockH), behavior });
    }
  }, []);

  // Scroll spy for sticky dock tabs & phase pill
  const handleScroll = useCallback(() => {
    const scroller = scrollRef.current;
    if (!scroller) return;
    const matrixEl = scroller.querySelector<HTMLElement>("#df-matrix");
    const sheetEl = scroller.querySelector<HTMLElement>("#df-sheet");
    const st = scroller.scrollTop;
    if (matrixEl && st >= matrixEl.offsetTop - 130) {
      setScrollTab("matrix");
    } else if (sheetEl && st >= sheetEl.offsetTop - 140) {
      setScrollTab("sheet");
    } else {
      setScrollTab("top");
    }
  }, []);

  // Keyboard shortcuts inside DraftView (`/` search, `1-6` quick-pick card, `Esc` clear)
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const inInput =
        target != null &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.tagName === "SELECT");

      if (e.key === "/" && !inInput && !pickerTarget) {
        e.preventDefault();
        searchInputRef.current?.focus();
        return;
      }
      if (e.key === "Escape" && inInput && target === searchInputRef.current) {
        e.preventDefault();
        setSearchQuery("");
        searchInputRef.current?.blur();
        return;
      }
      if (!inInput && !pickerTarget && !e.ctrlKey && !e.altKey && !e.metaKey) {
        if (/^[1-6]$/.test(e.key)) {
          const idx = Number(e.key) - 1;
          const card = filteredCards[idx];
          if (card) {
            playUiTick();
            setSelectedChampId(card.championId);
          }
        }
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [filteredCards, pickerTarget]);

  // Actions
  const handleFocusRole = (r: Role) => {
    playUiTick();
    setActiveRole(r);
    setPhaseTab("pick");
    setSearchQuery("");
    setSelectedChampId(null);
    setSuggestedAllyRole(null);
    jumpTo("top");
  };

  const handleSelectPhase = (next: DraftPhaseTab) => {
    playUiTick();
    if (next === "build") {
      setPhaseTab("pick");
      jumpTo("sheet");
      return;
    }
    if (next === "pick" && phaseTab === "pick" && (scrollRef.current?.scrollTop ?? 0) > 40) {
      jumpTo("top");
      return;
    }
    setPhaseTab(next);
    setSearchQuery("");
    setSelectedChampId(null);
    jumpTo("top");
  };

  const handleConfirmAction = () => {
    if (!selectedCard) return;
    const cid = selectedCard.championId;
    const cname = catalog.champions.get(cid)?.name ?? `#${cid}`;

    if (phaseTab === "ban") {
      playBuildSelect();
      if (!liveDraft) {
        setDraft((prev) => {
          const nextBans = prev.allyBans.includes(cid)
            ? prev.allyBans
            : [...prev.allyBans.slice(0, 4), cid];
          return { ...prev, allyBans: nextBans };
        });
      }
      setPhaseTab("pick");
      setSelectedChampId(null);
      onToast?.(`Banned ${cname}`);
      return;
    }

    if (helpingAlly) {
      playBuildSelect();
      if (!liveDraft) {
        setDraft((prev) => ({
          ...prev,
          allies: prev.allies.map((s, idx) =>
            idx === activeSlotIdx ? { ...s, championId: cid, completed: true } : s,
          ),
        }));
        onToast?.(`Assigned ${cname} to ${roleLabel(activeRole)}`);
      } else {
        setSuggestedAllyRole(activeRole);
        onToast?.(`Suggested ${cname} for ${roleLabel(activeRole)}`);
      }
      return;
    }

    if (isAlreadyLockedInSlot) {
      playUiTick();
      jumpTo("sheet");
      return;
    }

    playBuildSelect();
    if (!liveDraft) {
      setDraft((prev) => ({
        ...prev,
        allies: prev.allies.map((s, idx) =>
          idx === activeSlotIdx
            ? { ...s, championId: cid, completed: true, isLocalPlayer: true }
            : s,
        ),
        localChampion: cid,
      }));
      onToast?.(`Locked in ${cname} (${roleLabel(activeRole)})`);
    }
    jumpTo("sheet");
  };

  const handleUpdateSlot = (
    side: "allies" | "enemies",
    idx: number,
    championId: ChampionId | null,
  ) => {
    setDraft((prev) => {
      const nextSide: DraftSlot_Serialize[] = prev[side].map((slot, i) =>
        i === idx ? { ...slot, championId, completed: championId != null } : slot,
      );
      const nextLocal =
        side === "allies" && prev.allies[idx]?.isLocalPlayer
          ? championId
          : prev.localChampion;
      return { ...prev, [side]: nextSide, localChampion: nextLocal };
    });
  };

  const handleUpdateBan = (
    side: "allies" | "enemies",
    banIdx: number,
    championId: ChampionId | null,
  ) => {
    setDraft((prev) => {
      const key = side === "allies" ? "allyBans" : "enemyBans";
      const list = [...prev[key]];
      if (championId == null) {
        list.splice(banIdx, 1);
      } else if (banIdx < list.length) {
        list[banIdx] = championId;
      } else if (list.length < 5) {
        list.push(championId);
      }
      return { ...prev, [key]: list };
    });
  };

  const handleCardPointerMove = (e: MouseEvent<HTMLButtonElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    e.currentTarget.style.setProperty("--x", `${e.clientX - rect.left}px`);
    e.currentTarget.style.setProperty("--y", `${e.clientY - rect.top}px`);
  };

  // Win odds projection math — 100% consistent between card badge (+X.X%) and hero odds bar!
  const effectiveDelta = useMemo(() => {
    if (phaseTab === "ban" || isAlreadyLockedInSlot) return 0;
    return selectedCard?.delta ?? 0;
  }, [phaseTab, isAlreadyLockedInSlot, selectedCard]);

  const finalProjectedProb = Math.min(
    85,
    Math.max(15, Number((baseWinProb + effectiveDelta).toFixed(1))),
  );

  const projBarLeft =
    effectiveDelta >= 0 ? baseWinProb : Math.max(0, baseWinProb + effectiveDelta);
  const projBarWidth = Math.min(100 - projBarLeft, Math.abs(effectiveDelta));

  const previewChampionByRole = useMemo<Partial<Record<Role, ChampionId>>>(() => {
    if (phaseTab === "ban" || isAlreadyLockedInSlot || effectiveSelectedId == null) {
      return {};
    }
    return { [activeRole]: effectiveSelectedId };
  }, [phaseTab, isAlreadyLockedInSlot, effectiveSelectedId, activeRole]);

  const allyDmg = view.allyDamage ?? { physicalPct: 50, magicPct: 45, truePct: 5 };
  const activeVisualNav: DraftPhaseTab =
    scrollTab !== "top" ? "build" : phaseTab;

  const displayedAllyHelpRole = helpingAlly ? activeRole : quickAllyRole;

  return (
    <div className="df-root">
      <div
        className="df-app"
        style={{ ["--accent" as string]: accentColor } as CSSProperties}
      >
        {/* ── LEFT RAIL: YOUR TEAM (BLUE) ── */}
        <DraftTeamRail
          side="allies"
          slots={draft.allies}
          bans={draft.allyBans}
          winPct={baseWinProb}
          damageProfile={allyDmg}
          banPhase={phaseTab === "ban"}
          isLive={liveDraft != null}
          activeRole={activeRole}
          localRole={localRole}
          previewChampionByRole={previewChampionByRole}
          catalog={catalog}
          onFocusLane={handleFocusRole}
          onEditSlot={(side, idx, role, hasChampion) =>
            setPickerTarget({
              kind: "slot",
              side,
              idx,
              label: `Blue · ${roleLabel(role)}`,
              hasChampion,
            })
          }
          onEditBan={(side, banIdx, hasChampion) =>
            setPickerTarget({
              kind: "ban",
              side,
              banIdx,
              label: `Ally Ban #${banIdx + 1}`,
              hasChampion,
            })
          }
          onShowTooltip={tooltip.show}
          onMoveTooltip={tooltip.move}
          onHideTooltip={tooltip.hide}
        />

        {/* ── CENTER STAGE ── */}
        <section className="df-center">
          {/* Pure, unobstructed Hero Win Probability Band with Bayer Rift Panorama */}
          <div className="df-hero">
            <canvas ref={riftCanvasRef} className="df-hero-canvas" aria-hidden="true" />
            <div className="df-hero-top">
              <strong className="df-hero-title">
                {phaseTab === "ban" ? "Ban phase" : "Win probability"}
              </strong>

              <span className="df-push df-hero-tag">
                {phaseTab === "ban"
                  ? "Waiting for picks"
                  : effectiveDelta !== 0 && selectedChamp
                  ? `With ${selectedChamp.name}`
                  : isAlreadyLockedInSlot
                  ? "Locked in"
                  : "Even draft"}
              </span>

              {phaseTab !== "ban" && (
                <div className="flex items-center gap-1.5">
                  <span className="df-hero-pct text-[#f4f4f6]">{fmtPct(baseWinProb)}</span>
                  {effectiveDelta !== 0 && (
                    <>
                      <span className="text-xs text-[#a1a1aa]">→</span>
                      <span
                        className={`df-hero-pct ${
                          effectiveDelta > 0 ? "text-[#4ade80]" : "text-[#fb7185]"
                        }`}
                      >
                        {fmtPct(finalProjectedProb)}
                      </span>
                    </>
                  )}
                </div>
              )}
            </div>

            {/* Segmented Win Odds Bar + Hatched Projection Overlay */}
            <div
              className="df-odds-bar"
              style={{ opacity: phaseTab === "ban" ? 0.22 : 1 }}
            >
              <div
                className="df-odds-blue"
                style={{ width: `${phaseTab === "ban" ? 50 : baseWinProb}%` }}
              />
              <div className="df-odds-red" />
              <div className="df-odds-ticks" />
              <div className="df-odds-mid" />
              {phaseTab !== "ban" && projBarWidth > 0.05 && (
                <div
                  className={`df-odds-proj ${effectiveDelta >= 0 ? "is-gain" : "is-loss"}`}
                  style={{
                    left: `${projBarLeft}%`,
                    width: `${projBarWidth}%`,
                  }}
                />
              )}
            </div>
          </div>

          {/* Scrollable Command Deck */}
          <div ref={scrollRef} onScroll={handleScroll} className="df-scroll">
            {/* ARAM / Mayhem Bench Bar if present */}
            {draft.benchChampions.length > 0 && (
              <div className="df-bench-bar">
                <span className="df-label">Bench</span>
                <div className="flex flex-wrap items-center gap-1.5">
                  {draft.benchChampions.map((cid) => {
                    const c = catalog.champions.get(cid);
                    if (!c) return null;
                    const active = inspectedChampId === cid;
                    return (
                      <button
                        key={cid}
                        type="button"
                        onClick={() => {
                          playUiTick();
                          setSelectedChampId(cid);
                        }}
                        className={`flex items-center gap-1.5 rounded-md border px-2 py-1 text-xs transition-colors ${
                          active
                            ? "border-[var(--accent)] bg-[var(--glow)] text-white"
                            : "border-white/10 bg-[#14151c] text-[#d4d4d8] hover:border-white/25"
                        }`}
                      >
                        <img
                          src={c.iconUrl}
                          alt={c.name}
                          className="h-5 w-5 rounded object-cover"
                        />
                        <span>{c.name}</span>
                      </button>
                    );
                  })}
                </div>
              </div>
            )}

            {/* Controls Header Row */}
            <div className="df-control">
              <h1>
                {phaseTab === "ban"
                  ? "Ban suggestions"
                  : helpingAlly
                  ? `Picks for ${roleLabel(activeRole).toLowerCase()}`
                  : "Your picks"}
              </h1>

              <span className="df-context-pill">
                <RoleIcon role={activeRole} className="h-4 w-4" />
                <span>
                  {phaseTab === "ban"
                    ? `For ${roleLabel(activeRole)}`
                    : enemyLaneChamp
                    ? `${roleLabel(activeRole)} vs ${enemyLaneChamp.name}`
                    : `${roleLabel(activeRole)}`}
                </span>
              </span>

              {/* Inline Suggestion Filter */}
              <label className="df-search">
                <Search className="h-3.5 w-3.5 shrink-0" />
                <input
                  ref={searchInputRef}
                  type="text"
                  value={searchQuery}
                  onChange={(e) => setSearchQuery(e.target.value)}
                  placeholder="Filter picks…"
                />
                {searchQuery ? (
                  <button
                    type="button"
                    aria-label="Clear filter"
                    onClick={() => setSearchQuery("")}
                    className="text-[#a1a1aa] hover:text-white"
                  >
                    <X className="h-3 w-3" />
                  </button>
                ) : (
                  <kbd>/</kbd>
                )}
              </label>

              <div className="df-push" />

              {/* Phase switcher (Bans / Picks / Build) */}
              <div className="df-tabs">
                {(
                  [
                    ["ban", "Bans"],
                    ["pick", "Picks"],
                    ["build", "Build"],
                  ] as Array<[DraftPhaseTab, string]>
                ).map(([id, label]) => (
                  <button
                    key={id}
                    type="button"
                    className={activeVisualNav === id ? "is-on" : ""}
                    onClick={() => handleSelectPhase(id)}
                  >
                    {label}
                  </button>
                ))}
              </div>

              {/* Role target switcher (My pick vs Help teammate) */}
              {phaseTab !== "ban" && (
                <div className="df-tabs">
                  <button
                    type="button"
                    className={!helpingAlly ? "is-on" : ""}
                    onClick={() => handleFocusRole(localRole)}
                  >
                    <RoleIcon role={localRole} className="h-3.5 w-3.5" />
                    <span>My pick</span>
                  </button>
                  <button
                    type="button"
                    className={helpingAlly ? "is-on" : ""}
                    onClick={() => handleFocusRole(displayedAllyHelpRole)}
                  >
                    <RoleIcon role={displayedAllyHelpRole} className="h-3.5 w-3.5" />
                    <span>Help {roleLabel(displayedAllyHelpRole).toLowerCase()}</span>
                  </button>
                </div>
              )}

              {/* Practice Draft quick actions */}
              {!liveDraft && (
                <div className="flex items-center gap-1.5">
                  <button
                    type="button"
                    className="df-soft !px-2.5 !py-1.5"
                    title="Load sample mid-draft scenario"
                    onClick={() => {
                      playUiTick();
                      setDraft(createSampleDraft(catalog));
                      setLocalRole("mid");
                      setActiveRole("mid");
                      setPhaseTab("pick");
                      setSelectedChampId(null);
                      onToast?.("Loaded sample practice draft");
                    }}
                  >
                    <Sparkles className="h-3.5 w-3.5 text-[var(--accent)]" />
                  </button>
                  <button
                    type="button"
                    className="df-soft !px-2.5 !py-1.5"
                    title="Clear draft board"
                    onClick={() => {
                      playUiTick();
                      setDraft(createEmptyDraft(draft.mode));
                      setSelectedChampId(null);
                      onToast?.("Draft board cleared");
                    }}
                  >
                    {draft.allies.some((s) => s.championId != null) ||
                    draft.enemies.some((s) => s.championId != null) ? (
                      <Trash2 className="h-3.5 w-3.5" />
                    ) : (
                      <RotateCcw className="h-3.5 w-3.5" />
                    )}
                  </button>
                </div>
              )}
            </div>

            {/* ── SUGGESTION CARDS GRID (6-COL RESPONSIVE WITH TIER LIST MARKS) ── */}
            {filteredCards.length > 0 ? (
              <div className="df-cards">
                {filteredCards.map((card, idx) => {
                  const champ = catalog.champions.get(card.championId);
                  if (!champ) return null;
                  const isSelected = card.championId === effectiveSelectedId;
                  const isBanMode = phaseTab === "ban";
                  const deltaPositive = !isBanMode && card.delta >= 0;

                  return (
                    <button
                      key={`${phaseTab}-${activeRole}-${card.championId}`}
                      type="button"
                      className={`df-card ${isSelected ? "is-selected" : ""}`}
                      style={{ animationDelay: `${Math.min(idx, 11) * 20}ms` }}
                      onPointerMove={handleCardPointerMove}
                      onClick={() => {
                        playUiTick();
                        setSelectedChampId(card.championId);
                        setSuggestedAllyRole(null);
                      }}
                    >
                      <img
                        src={champLoadingUrl(champ.key)}
                        alt={champ.name}
                        draggable={false}
                        className="df-card-img"
                        onError={(e) => {
                          const target = e.currentTarget as HTMLImageElement;
                          if (!target.dataset.fallback) {
                            target.dataset.fallback = "1";
                            target.src = champSplashUrl(champ.key);
                          }
                        }}
                      />

                      {/* Refined Tier List letter mark (matching Astra's final approved style) */}
                      <div className="df-rank-cell">
                        <span
                          className="df-tier-mark"
                          style={{ ["--tone" as string]: TIER_TONES[card.tier] }}
                          title={`Tier ${card.tier}`}
                        >
                          <span className="df-tier-letter">{renderTierLetter(card.tier)}</span>
                        </span>
                      </div>

                      {/* Selected checkmark */}
                      <span className="df-chosen-mark" aria-hidden="true">
                        <Check className="h-3 w-3 stroke-[2.8]" />
                      </span>

                      <b className="df-card-name">
                        {card.inPool && (
                          <span
                            className="df-pool-dot"
                            title="In your pinned Champion Pool"
                          />
                        )}
                        {champ.name}
                      </b>

                      <span
                        className={`df-chance-cell ${
                          isBanMode
                            ? "text-[#fb7185]"
                            : deltaPositive
                            ? "text-[#4ade80]"
                            : "text-[#fb7185]"
                        }`}
                      >
                        {isBanMode ? fmtPct(card.delta) : fmtDelta(card.delta)}
                      </span>
                    </button>
                  );
                })}
              </div>
            ) : (
              <div className="rounded-xl border border-white/[0.08] bg-[#0e0f14] py-10 text-center text-xs text-[#a1a1aa]">
                No matching suggestions for “{searchQuery}”.
              </div>
            )}

            {/* ── TACTICAL LEAD & PRIMARY CTA STRIP ── */}
            {selectedCard && selectedChamp && (
              <div className="df-lead">
                <p>
                  <b>{selectedChamp.name}</b>
                  {selectedCard.reason}
                </p>

                <button
                  type="button"
                  className="df-soft"
                  onClick={() => {
                    playUiTick();
                    jumpTo("matrix");
                  }}
                >
                  <Box className="h-3.5 w-3.5" />
                  <span>Items ↓</span>
                </button>

                <button
                  type="button"
                  className="df-primary cta-sweep"
                  onClick={handleConfirmAction}
                >
                  {phaseTab === "ban" ? (
                    <>
                      <Ban className="h-3.5 w-3.5" />
                      <span>Ban {selectedChamp.name}</span>
                    </>
                  ) : helpingAlly ? (
                    suggestedAllyRole === activeRole ? (
                      <>
                        <Check className="h-3.5 w-3.5 text-[#16a34a]" />
                        <span>Suggested</span>
                      </>
                    ) : (
                      <span>
                        {liveDraft
                          ? `Suggest ${selectedChamp.name}`
                          : `Assign ${selectedChamp.name}`}
                      </span>
                    )
                  ) : isAlreadyLockedInSlot ? (
                    <span>View setup ↓</span>
                  ) : (
                    <span>Lock in {selectedChamp.name}</span>
                  )}
                </button>
              </div>
            )}

            <div className="dither-rule" />

            {/* ── STICKY DOCK + 3-COLUMN BUILD SHEET + ITEM EXPLORER ── */}
            <DraftBuildSheet
              championId={inspectedChampId}
              role={activeRole}
              mode={draft.mode}
              build={activeBuild}
              loading={buildLoading}
              accentHex={accentColor}
              activeDockSection={scrollTab === "matrix" ? "matrix" : "sheet"}
              catalog={catalog}
              onJump={jumpTo}
              onOpenFullBuild={onSelectChampion}
              onToast={onToast}
              onShowTooltip={tooltip.show}
              onMoveTooltip={tooltip.move}
              onHideTooltip={tooltip.hide}
            />
          </div>
        </section>

        {/* ── RIGHT RAIL: ENEMIES (RED) ── */}
        <DraftTeamRail
          side="enemies"
          slots={draft.enemies}
          bans={draft.enemyBans}
          winPct={Math.max(0, 100 - baseWinProb)}
          banPhase={phaseTab === "ban"}
          isLive={liveDraft != null}
          activeRole={null}
          localRole={localRole}
          catalog={catalog}
          onEditSlot={(side, idx, role, hasChampion) =>
            setPickerTarget({
              kind: "slot",
              side,
              idx,
              label: `Red · ${roleLabel(role)}`,
              hasChampion,
            })
          }
          onEditBan={(side, banIdx, hasChampion) =>
            setPickerTarget({
              kind: "ban",
              side,
              banIdx,
              label: `Enemy Ban #${banIdx + 1}`,
              hasChampion,
            })
          }
          onShowTooltip={tooltip.show}
          onMoveTooltip={tooltip.move}
          onHideTooltip={tooltip.hide}
        />
      </div>

      {/* Champion Picker Command Palette for editing any slot or ban */}
      <CommandPalette
        open={pickerTarget != null}
        catalog={catalog}
        title={pickerTarget?.label}
        placeholder="Choose a champion…"
        allowClear={pickerTarget?.hasChampion ?? false}
        onClose={() => setPickerTarget(null)}
        onSelectChampion={(cid) => {
          if (!pickerTarget) return;
          if (pickerTarget.kind === "slot") {
            handleUpdateSlot(pickerTarget.side, pickerTarget.idx, cid);
          } else {
            handleUpdateBan(pickerTarget.side, pickerTarget.banIdx, cid);
          }
        }}
        onClearSelection={() => {
          if (!pickerTarget) return;
          if (pickerTarget.kind === "slot") {
            handleUpdateSlot(pickerTarget.side, pickerTarget.idx, null);
          } else {
            handleUpdateBan(pickerTarget.side, pickerTarget.banIdx, null);
          }
        }}
      />

      {/* Rich Floating Game Tooltip */}
      <GameTooltip state={tooltip.state} />
    </div>
  );
}
