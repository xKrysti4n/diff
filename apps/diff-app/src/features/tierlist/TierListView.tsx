import { type CSSProperties, useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  ArrowDown,
  ArrowUp,
  Check,
  ChevronDown,
  ChevronRight,
  Flame,
  Hexagon,
  Layers,
  LayoutGrid,
  List,
  MousePointerClick,
  Search,
  Snowflake,
  Swords,
  X,
} from "lucide-react";
import {
  commands,
  type ChampionId,
  type GameMode,
  type RankTier,
  type Role,
  type Tier,
  type TierListEntry_Serialize,
} from "../../bindings";
import { GameTooltip, useGameTooltip } from "../../components/GameTooltip";
import { RoleIcon } from "../../components/RoleIcon";
import type { CatalogIndex } from "../../lib/catalog";
import { fmtInt, fmtPct, modeLabel } from "../../lib/format";
import { playBuildSelect, playUiTick } from "../../lib/sound";
import { atmosphere, drawRift, drawValley, type Atmosphere } from "./riftScene";
import "./tierlist.css";

interface TierListViewProps {
  catalog: CatalogIndex;
  mode: GameMode;
  onModeChange: (mode: GameMode) => void;
  onSelectChampion: (id: ChampionId, role: Role | null) => void;
}

type SortField = "winRate" | "pickRate" | "banRate" | "matches";
type ViewStyle = "board" | "table";

const MODES: GameMode[] = ["rankedSolo", "aram", "aramMayhem", "arena"];
const ROLES_ALL: Array<Role | null> = [null, "top", "jungle", "mid", "adc", "support"];
const ROLES_FIVE: Role[] = ["top", "jungle", "mid", "adc", "support"];

const ROLE_DISPLAY: Record<Role, string> = {
  top: "Top",
  jungle: "Jungle",
  mid: "Mid",
  adc: "Bot",
  support: "Support",
};

const RANKS: Array<{ value: RankTier; label: string }> = [
  { value: "emeraldPlus", label: "Emerald+" },
  { value: "diamondPlus", label: "Diamond+" },
  { value: "masterPlus", label: "Master+" },
  { value: "all", label: "All ranks" },
];

const TIER_ORDER: Record<Tier, number> = {
  "S+": 0,
  S: 1,
  A: 2,
  B: 3,
  C: 4,
  D: 5,
};

const TIER_TONES: Record<Tier, string> = {
  "S+": "#e5b85c",
  S: "#a78bfa",
  A: "#5eead4",
  B: "#a1a1aa",
  C: "#d9895b",
  D: "#e06c75",
};

const RANK_CREST_URL: Record<RankTier, string> = {
  emeraldPlus:
    "https://raw.communitydragon.org/latest/plugins/rcp-fe-lol-static-assets/global/default/images/ranked-mini-crests/emerald.svg",
  diamondPlus:
    "https://raw.communitydragon.org/latest/plugins/rcp-fe-lol-static-assets/global/default/images/ranked-mini-crests/diamond.svg",
  masterPlus:
    "https://raw.communitydragon.org/latest/plugins/rcp-fe-lol-static-assets/global/default/images/ranked-mini-crests/master.svg",
  all: "https://raw.communitydragon.org/latest/plugins/rcp-fe-lol-static-assets/global/default/images/ranked-mini-crests/unranked.svg",
};

function ModeIcon({ mode }: { mode: GameMode }) {
  switch (mode) {
    case "rankedSolo":
      return <Swords className="h-4 w-4 text-[#d4d4d8]" />;
    case "aram":
      return <Snowflake className="h-4 w-4 text-[#d4d4d8]" />;
    case "aramMayhem":
      return <Flame className="h-4 w-4 text-[#d4d4d8]" />;
    case "arena":
      return <Hexagon className="h-4 w-4 text-[#d4d4d8]" />;
    default:
      return <Swords className="h-4 w-4 text-[#d4d4d8]" />;
  }
}

function wrTone(wr: number): string {
  if (wr >= 51.5) return "var(--tl-sky)";
  if (wr < 49.5) return "var(--tl-red)";
  return "#e4e4e7";
}

function normalizeQuery(s: string): string {
  return s.toLowerCase().replace(/[ ’']/g, "");
}

interface RankedEntry extends TierListEntry_Serialize {
  pos: number;
}

export function TierListView({
  catalog,
  mode,
  onModeChange,
  onSelectChampion,
}: TierListViewProps) {
  const [role, setRole] = useState<Role | null>(null);
  const [rank, setRank] = useState<RankTier>("emeraldPlus");
  const [openMenu, setOpenMenu] = useState<"mode" | "rank" | null>(null);
  const [search, setSearch] = useState("");
  const [viewStyle, setViewStyle] = useState<ViewStyle>("board");
  const [entries, setEntries] = useState<TierListEntry_Serialize[]>([]);
  const [sortField, setSortField] = useState<SortField | null>(null);
  const [sortDir, setSortDir] = useState<1 | -1>(1);
  const [loading, setLoading] = useState(true);

  const stageRef = useRef<HTMLDivElement>(null);
  const sceneCanvasRef = useRef<HTMLCanvasElement>(null);
  const westCanvasRef = useRef<HTMLCanvasElement>(null);
  const eastCanvasRef = useRef<HTMLCanvasElement>(null);
  const resultsRef = useRef<HTMLDivElement>(null);
  const searchInputRef = useRef<HTMLInputElement>(null);
  const filterGroupRef = useRef<HTMLDivElement>(null);
  const currentLightRef = useRef<Atmosphere | null>(null);
  const hasSidesRef = useRef(false);

  const tooltip = useGameTooltip();
  const isRanked = mode === "rankedSolo";
  const isBoard = viewStyle === "board";
  const isMatrix = isBoard && isRanked && role === null;

  // Reactive local wall-clock day-night panorama + widescreen valley wings
  useEffect(() => {
    let timerId: number | undefined;
    const stageEl = stageRef.current;

    const paintWings = (light: Atmosphere) => {
      if (westCanvasRef.current) drawValley(westCanvasRef.current, light, false);
      if (eastCanvasRef.current) drawValley(eastCanvasRef.current, light, true);
    };

    const syncWings = () => {
      if (!stageEl) return;
      const visible = stageEl.clientWidth >= 1400;
      if (visible && !hasSidesRef.current && currentLightRef.current) {
        paintWings(currentLightRef.current);
      }
      hasSidesRef.current = visible;
    };

    const paintTime = () => {
      window.clearTimeout(timerId);
      const now = new Date();
      const hour = now.getHours() + now.getMinutes() / 60;
      const prev = currentLightRef.current;
      if (!prev || prev.hour !== hour) {
        const light = atmosphere(hour);
        currentLightRef.current = light;
        if (sceneCanvasRef.current) {
          drawRift(sceneCanvasRef.current, light);
        }
        if (hasSidesRef.current) {
          paintWings(light);
        }
      }
      if (!document.hidden) {
        const delay = 60026 - (now.getSeconds() * 1000 + now.getMilliseconds());
        timerId = window.setTimeout(paintTime, delay);
      }
    };

    const onVisibility = () => {
      if (document.hidden) {
        window.clearTimeout(timerId);
      } else {
        paintTime();
      }
    };

    syncWings();
    paintTime();

    const ro = stageEl ? new ResizeObserver(syncWings) : null;
    if (stageEl && ro) ro.observe(stageEl);

    window.addEventListener("focus", paintTime);
    document.addEventListener("visibilitychange", onVisibility);

    return () => {
      window.clearTimeout(timerId);
      ro?.disconnect();
      window.removeEventListener("focus", paintTime);
      document.removeEventListener("visibilitychange", onVisibility);
    };
  }, []);

  // Fetch once per (mode, rank); role, search, and sort happen instantaneously client-side
  useEffect(() => {
    let active = true;
    setLoading(true);
    commands
      .getTierList({
        mode,
        role: null,
        rank,
        search: null,
      })
      .then((res) => {
        if (active) setEntries(res);
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [mode, rank]);

  // Base ranked order (tier S+ -> D, then WR descending) with stable positions
  const baseRanked = useMemo<RankedEntry[]>(() => {
    const copy = [...entries];
    copy.sort((a, b) => {
      const tierCmp = (TIER_ORDER[a.tier] ?? 9) - (TIER_ORDER[b.tier] ?? 9);
      if (tierCmp !== 0) return tierCmp;
      return (b.winRate ?? 0) - (a.winRate ?? 0);
    });
    return copy.map((e, i) => ({ ...e, pos: i + 1 }));
  }, [entries]);

  const rows = useMemo<RankedEntry[]>(() => {
    const needle = normalizeQuery(search.trim());
    const filtered = baseRanked.filter((e) => {
      if (isRanked && role !== null && e.role !== role) return false;
      if (needle) {
        const champ = catalog.champions.get(e.championId);
        const name = normalizeQuery(champ?.name ?? "");
        if (!name.includes(needle)) return false;
      }
      return true;
    });

    if (!isBoard && sortField) {
      filtered.sort((a, b) => {
        const av =
          sortField === "matches" ? a.matches : (a[sortField] ?? 0);
        const bv =
          sortField === "matches" ? b.matches : (b[sortField] ?? 0);
        return sortDir * (bv - av);
      });
    }
    return filtered;
  }, [baseRanked, isRanked, role, search, catalog.champions, isBoard, sortField, sortDir]);

  // Group consecutive rows by tier (matches Astra's prototype)
  const packs = useMemo(() => {
    const groups: Array<{ tier: Tier; entries: RankedEntry[] }> = [];
    for (const e of rows) {
      const last = groups[groups.length - 1];
      if (!last || last.tier !== e.tier) {
        groups.push({ tier: e.tier, entries: [e] });
      } else {
        last.entries.push(e);
      }
    }
    return groups;
  }, [rows]);

  // Reset scroll top when view/filters change
  useEffect(() => {
    if (resultsRef.current) resultsRef.current.scrollTop = 0;
  }, [mode, rank, role, viewStyle, sortField, sortDir, search]);

  const handleOpenChampion = useCallback(
    (championId: ChampionId, entryRole: Role | null) => {
      tooltip.hide();
      playBuildSelect();
      onSelectChampion(championId, entryRole);
    },
    [onSelectChampion, tooltip],
  );

  // Global keyboard shortcuts & click-outside for menus
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        if (openMenu) {
          setOpenMenu(null);
          return;
        }
        if (search) {
          setSearch("");
          return;
        }
        if (document.activeElement === searchInputRef.current) {
          searchInputRef.current?.blur();
        }
        return;
      }

      if (
        e.key === "/" &&
        !e.ctrlKey &&
        !e.metaKey &&
        !e.altKey &&
        document.activeElement?.tagName !== "INPUT" &&
        document.activeElement?.tagName !== "TEXTAREA" &&
        document.activeElement?.tagName !== "SELECT"
      ) {
        e.preventDefault();
        setOpenMenu(null);
        searchInputRef.current?.focus();
        searchInputRef.current?.select();
        return;
      }

      if (
        e.key === "Enter" &&
        document.activeElement === searchInputRef.current &&
        rows.length > 0
      ) {
        e.preventDefault();
        handleOpenChampion(rows[0].championId, rows[0].role);
      }
    };

    const onMouseDown = (e: MouseEvent) => {
      if (
        filterGroupRef.current &&
        !filterGroupRef.current.contains(e.target as Node)
      ) {
        setOpenMenu(null);
      }
    };

    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("mousedown", onMouseDown);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("mousedown", onMouseDown);
    };
  }, [openMenu, search, rows, handleOpenChampion]);

  const handleModeSelect = (m: GameMode) => {
    setOpenMenu(null);
    if (mode !== m) {
      playUiTick();
      setRole(null);
      setSearch("");
      setSortField(null);
      setSortDir(1);
      onModeChange(m);
    }
  };

  const handleRankSelect = (r: RankTier) => {
    setOpenMenu(null);
    if (rank !== r) {
      playUiTick();
      setRank(r);
    }
  };

  const handleSort = (field: SortField) => {
    playUiTick();
    if (sortField !== field) {
      setSortField(field);
      setSortDir(1);
    } else if (sortDir === 1) {
      setSortDir(-1);
    } else {
      setSortField(null);
      setSortDir(1);
    }
  };

  const handleResetFilters = () => {
    playUiTick();
    setRole(null);
    setSearch("");
    setSortField(null);
    setSortDir(1);
  };

  const activeRankLabel = RANKS.find((r) => r.value === rank)?.label ?? "Emerald+";

  const renderSortButton = (
    field: SortField,
    label: string,
    extraClass = "",
  ) => {
    const active = sortField === field && !isBoard;
    return (
      <button
        type="button"
        onClick={() => handleSort(field)}
        aria-label={`Sort by ${label}`}
        aria-pressed={active}
        className={extraClass}
      >
        {label}
        {active &&
          (sortDir === -1 ? (
            <ArrowUp className="h-3 w-3" />
          ) : (
            <ArrowDown className="h-3 w-3" />
          ))}
      </button>
    );
  };

  const renderBoardTile = (entry: RankedEntry) => {
    const champ = catalog.champions.get(entry.championId);
    const name = champ?.name ?? `#${entry.championId}`;
    const wr = entry.winRate ?? 50;
    return (
      <button
        key={`${entry.championId}-${entry.role ?? "any"}`}
        type="button"
        onClick={() => handleOpenChampion(entry.championId, entry.role)}
        onMouseEnter={(e) =>
          tooltip.show(e, {
            title: name,
            subtitle: `${entry.tier} Tier · ${fmtPct(entry.winRate)} WR`,
            description: `${fmtInt(entry.matches)} games · Click for build & matchups`,
            iconUrl: champ?.iconUrl,
          })
        }
        onMouseMove={tooltip.move}
        onMouseLeave={tooltip.hide}
        className="tl-boardpick"
        style={{ "--value": wrTone(wr) } as CSSProperties}
      >
        <span className="tl-pic">
          {champ?.iconUrl && (
            <img
              src={champ.iconUrl}
              alt=""
              draggable={false}
              loading="lazy"
            />
          )}
        </span>
        <span className="tl-short">
          {name}
          <b className="tl-wr">{fmtPct(entry.winRate)}</b>
        </span>
      </button>
    );
  };

  const renderTableRow = (entry: RankedEntry) => {
    const champ = catalog.champions.get(entry.championId);
    const name = champ?.name ?? `#${entry.championId}`;
    const wr = entry.winRate ?? 50;
    const diff = wr - 50;
    const meterClipPct = Math.max(0, Math.min(100, (55 - wr) * 10));

    return (
      <div
        key={`${entry.championId}-${entry.role ?? "any"}`}
        role="button"
        tabIndex={0}
        onClick={() => handleOpenChampion(entry.championId, entry.role)}
        onKeyDown={(e) => {
          if (e.key === "Enter" || e.key === " ") {
            e.preventDefault();
            handleOpenChampion(entry.championId, entry.role);
          }
        }}
        className="tl-entry"
        style={{ "--value": wrTone(wr) } as CSSProperties}
      >
        <span className="tl-position">{entry.pos}</span>

        <button
          type="button"
          className="tl-rowname"
          onClick={(e) => {
            e.stopPropagation();
            handleOpenChampion(entry.championId, entry.role);
          }}
          aria-label={`${name}, ${entry.tier} tier, ${fmtPct(entry.winRate)} win rate`}
        >
          <span className="tl-pic">
            {champ?.iconUrl && (
              <img
                src={champ.iconUrl}
                alt=""
                draggable={false}
                loading="lazy"
              />
            )}
          </span>
          <span>{name}</span>
        </button>

        {isRanked && (
          <span
            className="tl-role-cell"
            title={entry.role ? ROLE_DISPLAY[entry.role] : undefined}
          >
            {entry.role && <RoleIcon role={entry.role} className="h-[20px] w-[20px]" />}
          </span>
        )}

        <span className="tl-stat tl-win">
          <b className="tl-wr">{fmtPct(entry.winRate)}</b>
          <span
            className="tl-meter"
            aria-hidden="true"
            onMouseEnter={(e) =>
              tooltip.show(e, {
                title: `${diff >= 0 ? "+" : ""}${diff.toFixed(1)} pp vs 50%`,
                subtitle: `${name} win rate`,
              })
            }
            onMouseMove={tooltip.move}
            onMouseLeave={tooltip.hide}
          >
            <i style={{ "--pct": `${meterClipPct}%` } as CSSProperties} />
          </span>
        </span>

        <span className="tl-stat">{fmtPct(entry.pickRate)}</span>

        {isRanked && (
          <>
            <span className="tl-stat tl-ban">{fmtPct(entry.banRate)}</span>
            <div className="tl-counterset">
              {entry.counters && entry.counters.length > 0 ? (
                entry.counters.slice(0, 3).map((cid) => {
                  const counterChamp = catalog.champions.get(cid);
                  if (!counterChamp) return null;
                  return (
                    <button
                      key={cid}
                      type="button"
                      className="tl-pic"
                      aria-label={`${counterChamp.name}, counter to ${name}`}
                      onMouseEnter={(e) =>
                        tooltip.show(e, {
                          title: `${counterChamp.name} counters ${name}`,
                          subtitle: "Hard Counter",
                          description: "Click to open build & matchup details",
                          iconUrl: counterChamp.iconUrl,
                        })
                      }
                      onMouseMove={tooltip.move}
                      onMouseLeave={tooltip.hide}
                      onClick={(e) => {
                        e.stopPropagation();
                        handleOpenChampion(cid, entry.role);
                      }}
                    >
                      <img
                        src={counterChamp.iconUrl}
                        alt=""
                        draggable={false}
                        loading="lazy"
                      />
                    </button>
                  );
                })
              ) : (
                <span className="tl-dash">—</span>
              )}
            </div>
          </>
        )}

        <span className="tl-games">{fmtInt(entry.matches)}</span>
        <span className="tl-arrow">
          <ChevronRight className="h-[15px] w-[15px]" />
        </span>
      </div>
    );
  };

  return (
    <div ref={stageRef} className="tl-stage">
      <div className="tl-world">
        <canvas
          ref={westCanvasRef}
          className="tl-valley tl-valley-west"
          aria-hidden="true"
        />
        <canvas
          ref={eastCanvasRef}
          className="tl-valley tl-valley-east"
          aria-hidden="true"
        />

        <section
          className={`tl-app ${isRanked ? "tl-ranked" : ""} ${
            isBoard ? "tl-board" : ""
          } ${isMatrix ? "tl-matrix" : ""}`}
          aria-label="Tier List"
        >
          {/* Masthead with reactive day-night pixel panorama */}
          <header className="tl-mast">
            <div className="tl-sky">
              <canvas
                ref={sceneCanvasRef}
                className="tl-scene"
                aria-hidden="true"
              />
            </div>

            <div className="tl-heading">
              <div className="tl-title">
                <h1>Tier List</h1>
                <span className="tl-patch">
                  Patch <b>{catalog.patch}</b>
                </span>
              </div>

              <div ref={filterGroupRef} className="tl-filter">
                {/* Queue Select */}
                <div className="tl-select">
                  <button
                    type="button"
                    className="tl-trigger"
                    aria-expanded={openMenu === "mode"}
                    onClick={() => {
                      playUiTick();
                      setOpenMenu((cur) => (cur === "mode" ? null : "mode"));
                    }}
                  >
                    <ModeIcon mode={mode} />
                    <span>{modeLabel(mode)}</span>
                    <ChevronDown className="tl-trigger-chevron" />
                  </button>

                  {openMenu === "mode" && (
                    <div className="tl-pop" role="menu">
                      {MODES.map((m) => (
                        <button
                          key={m}
                          type="button"
                          aria-pressed={mode === m}
                          onClick={() => handleModeSelect(m)}
                        >
                          <ModeIcon mode={m} />
                          <span>{modeLabel(m)}</span>
                          <Check
                            className="tl-pop-check"
                            style={{ visibility: mode === m ? "visible" : "hidden" }}
                          />
                        </button>
                      ))}
                    </div>
                  )}
                </div>

                {/* Rank Select (Ranked Solo only) */}
                {isRanked && (
                  <div className="tl-select">
                    <button
                      type="button"
                      className="tl-trigger"
                      aria-expanded={openMenu === "rank"}
                      onClick={() => {
                        playUiTick();
                        setOpenMenu((cur) => (cur === "rank" ? null : "rank"));
                      }}
                    >
                      <img
                        src={RANK_CREST_URL[rank]}
                        alt=""
                        className="tl-crest"
                        draggable={false}
                      />
                      <span>{activeRankLabel}</span>
                      <ChevronDown className="tl-trigger-chevron" />
                    </button>

                    {openMenu === "rank" && (
                      <div className="tl-pop" role="menu">
                        {RANKS.map((r) => (
                          <button
                            key={r.value}
                            type="button"
                            aria-pressed={rank === r.value}
                            onClick={() => handleRankSelect(r.value)}
                          >
                            <img
                              src={RANK_CREST_URL[r.value]}
                              alt=""
                              className="tl-crest"
                              draggable={false}
                            />
                            <span>{r.label}</span>
                            <Check
                              className="tl-pop-check"
                              style={{
                                visibility: rank === r.value ? "visible" : "hidden",
                              }}
                            />
                          </button>
                        ))}
                      </div>
                    )}
                  </div>
                )}
              </div>
            </div>
          </header>

          {/* Toolbar */}
          <div className="tl-toolbar">
            <div className="tl-segments" role="group" aria-label="Layout">
              <button
                type="button"
                aria-pressed={viewStyle === "board"}
                onClick={() => {
                  if (viewStyle !== "board") playUiTick();
                  setViewStyle("board");
                }}
              >
                <LayoutGrid className="h-3.5 w-3.5" />
                <span>Board</span>
              </button>
              <button
                type="button"
                aria-pressed={viewStyle === "table"}
                onClick={() => {
                  if (viewStyle !== "table") playUiTick();
                  setViewStyle("table");
                }}
              >
                <List className="h-3.5 w-3.5" />
                <span>Table</span>
              </button>
            </div>

            {isRanked && (
              <div className="tl-rolebar" role="group" aria-label="Filter by role">
                {ROLES_ALL.map((r) => {
                  const active = role === r;
                  const label = r ? ROLE_DISPLAY[r] : "All roles";
                  return (
                    <button
                      key={r ?? "all"}
                      type="button"
                      aria-label={label}
                      aria-pressed={active}
                      title={label}
                      onClick={() => {
                        if (role !== r) playUiTick();
                        setRole(r);
                      }}
                    >
                      {r === null ? (
                        <>
                          <Layers className="h-4 w-4" />
                          <span>All roles</span>
                        </>
                      ) : (
                        <RoleIcon role={r} className="h-[20px] w-[20px]" />
                      )}
                    </button>
                  );
                })}
              </div>
            )}

            <div className="tl-views">
              <div className="tl-search">
                <Search className="h-4 w-4 shrink-0" />
                <input
                  ref={searchInputRef}
                  type="text"
                  autoComplete="off"
                  spellCheck={false}
                  value={search}
                  onChange={(e) => setSearch(e.target.value)}
                  placeholder="Search champion"
                  aria-label="Search champions"
                />
                {search ? (
                  <button
                    type="button"
                    className="tl-clear"
                    aria-label="Clear search"
                    onClick={() => {
                      setSearch("");
                      searchInputRef.current?.focus();
                    }}
                  >
                    <X className="h-3.5 w-3.5" />
                  </button>
                ) : (
                  <kbd aria-hidden="true">/</kbd>
                )}
              </div>
            </div>
          </div>

          {/* Results region */}
          <div
            ref={resultsRef}
            className={`tl-results transition-opacity duration-150 ${
              loading && entries.length > 0 ? "opacity-65" : "opacity-100"
            }`}
            role="region"
            aria-label="Champion rankings"
            onScroll={() => tooltip.hide()}
          >
            {loading && entries.length === 0 ? (
              <div className="tl-empty">Loading tier list…</div>
            ) : (
              <>
                {/* Sticky Header: Table or 5-Role Matrix */}
                {!isBoard ? (
                  <div className="tl-header">
                    <span>Tier</span>
                    <span className="tl-poshead">#</span>
                    <span className="tl-champ-col">Champion</span>
                    {isRanked && <span className="tl-rolehead">Role</span>}
                    {renderSortButton("winRate", "Win rate")}
                    {renderSortButton("pickRate", "Pick")}
                    {isRanked && (
                      <>
                        {renderSortButton("banRate", "Ban", "tl-banhead")}
                        <span className="tl-counterhead">Counters</span>
                      </>
                    )}
                    {renderSortButton("matches", "Games", "tl-end-col tl-gameshead")}
                    <span />
                  </div>
                ) : isMatrix ? (
                  <div className="tl-header tl-boardhead">
                    <span>Tier</span>
                    {ROLES_FIVE.map((r) => (
                      <button
                        key={r}
                        type="button"
                        aria-label={`View ${ROLE_DISPLAY[r]} stats`}
                        title={`View ${ROLE_DISPLAY[r]} stats`}
                        onClick={() => {
                          playUiTick();
                          setRole(r);
                          setViewStyle("table");
                        }}
                      >
                        <RoleIcon role={r} className="h-[18px] w-[18px]" />
                        <span>{ROLE_DISPLAY[r]}</span>
                      </button>
                    ))}
                  </div>
                ) : null}

                {/* Tier Groups */}
                {packs.map((pack, packIdx) => (
                  <div
                    key={`${pack.tier}-${packIdx}`}
                    className="tl-group"
                    style={{ "--tone": TIER_TONES[pack.tier] } as CSSProperties}
                  >
                    <div className="tl-tier-rail">
                      <span className="tl-letter">
                        {pack.tier === "S+" ? (
                          <>
                            S<sup>+</sup>
                          </>
                        ) : (
                          pack.tier
                        )}
                      </span>
                    </div>

                    {isMatrix ? (
                      <div className="tl-boardgrid">
                        {ROLES_FIVE.map((r) => {
                          const colEntries = pack.entries.filter((e) => e.role === r);
                          return (
                            <div key={r} className="tl-lanecol">
                              {colEntries.length > 0 ? (
                                colEntries.map(renderBoardTile)
                              ) : (
                                <span className="tl-dash">–</span>
                              )}
                            </div>
                          );
                        })}
                      </div>
                    ) : isBoard ? (
                      <div className="tl-freegrid">
                        {pack.entries.map(renderBoardTile)}
                      </div>
                    ) : (
                      <div className="tl-pack">
                        {pack.entries.map(renderTableRow)}
                      </div>
                    )}
                  </div>
                ))}

                {rows.length === 0 && (
                  <div className="tl-empty">
                    <span>No champions match these filters.</span>
                    <button
                      type="button"
                      className="tl-reset"
                      onClick={handleResetFilters}
                    >
                      Clear filters
                    </button>
                  </div>
                )}
              </>
            )}
          </div>

          {/* Quiet Footer */}
          <div className="tl-foot">
            <span>
              <b className="tl-num">{rows.length}</b> champion
              {rows.length === 1 ? "" : "s"}
            </span>
            {isMatrix && (
              <span className="tl-hint">
                <MousePointerClick className="h-3.5 w-3.5" />
                Select a role for detailed stats
              </span>
            )}
          </div>
        </section>
      </div>

      <GameTooltip state={tooltip.state} />
    </div>
  );
}
