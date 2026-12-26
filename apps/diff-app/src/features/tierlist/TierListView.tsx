import { useEffect, useMemo, useRef, useState } from "react";
import {
  ArrowUpDown,
  Check,
  ChevronDown,
  ChevronRight,
  LayoutGrid,
  List,
  Search,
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
import { TierShield } from "../../components/TierShield";
import type { CatalogIndex } from "../../lib/catalog";
import {
  champSplashUrl,
  fmtInt,
  fmtPct,
  modeLabel,
  roleLabel,
  roleShort,
  tierAccentHex,
} from "../../lib/format";
import { playBuildSelect, playUiTick } from "../../lib/sound";

interface TierListViewProps {
  catalog: CatalogIndex;
  mode: GameMode;
  onModeChange: (mode: GameMode) => void;
  onSelectChampion: (id: ChampionId, role: Role | null) => void;
}

type SortField = "tier" | "winRate" | "pickRate" | "banRate" | "matches";
type ViewStyle = "table" | "board";

const MODES: GameMode[] = ["rankedSolo", "aramMayhem", "aram", "arena"];
const ROLES: Array<Role | null> = [null, "top", "jungle", "mid", "adc", "support"];
const RANKS: Array<{ value: RankTier; label: string }> = [
  { value: "emeraldPlus", label: "Emerald+" },
  { value: "diamondPlus", label: "Diamond+" },
  { value: "masterPlus", label: "Master+" },
  { value: "all", label: "All Ranks" },
];
const TIERS: Tier[] = ["S+", "S", "A", "B", "C", "D"];
const TIER_ORDER: Record<string, number> = { "S+": 0, S: 1, A: 2, B: 3, C: 4, D: 5 };

const TIER_RING: Record<Tier, { border: string; glow: string }> = {
  "S+": { border: "rgba(229, 184, 92, 0.68)", glow: "rgba(229, 184, 92, 0.24)" },
  S: { border: "rgba(167, 139, 250, 0.62)", glow: "rgba(167, 139, 250, 0.20)" },
  A: { border: "rgba(94, 234, 212, 0.52)", glow: "rgba(94, 234, 212, 0.16)" },
  B: { border: "rgba(161, 161, 170, 0.35)", glow: "transparent" },
  C: { border: "rgba(217, 137, 91, 0.45)", glow: "rgba(217, 137, 91, 0.14)" },
  D: { border: "rgba(224, 108, 117, 0.48)", glow: "rgba(224, 108, 117, 0.14)" },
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

function RankEmblem({ rank, className = "h-5 w-5" }: { rank: RankTier; className?: string }) {
  return (
    <img
      src={RANK_CREST_URL[rank]}
      alt=""
      aria-hidden="true"
      className={`${className} shrink-0 object-contain`}
      draggable={false}
    />
  );
}

export function TierListView({
  catalog,
  mode,
  onModeChange,
  onSelectChampion,
}: TierListViewProps) {
  const [role, setRole] = useState<Role | null>(null);
  const [rank, setRank] = useState<RankTier>("emeraldPlus");
  const [rankMenuOpen, setRankMenuOpen] = useState(false);
  const [search, setSearch] = useState("");
  const [viewStyle, setViewStyle] = useState<ViewStyle>("table");
  const [entries, setEntries] = useState<TierListEntry_Serialize[]>([]);
  const [sortField, setSortField] = useState<SortField>("tier");
  const [sortAsc, setSortAsc] = useState(true);
  const [loading, setLoading] = useState(true);
  const searchInputRef = useRef<HTMLInputElement>(null);
  const rankDropdownRef = useRef<HTMLDivElement>(null);
  const tooltip = useGameTooltip();

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setRankMenuOpen(false);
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
        searchInputRef.current?.focus();
      }
    };
    const onMouseDown = (e: MouseEvent) => {
      if (
        rankDropdownRef.current &&
        !rankDropdownRef.current.contains(e.target as Node)
      ) {
        setRankMenuOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("mousedown", onMouseDown);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("mousedown", onMouseDown);
    };
  }, []);

  // Fetch once per (mode, rank); role and search filter instantaneously client-side with zero flicker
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

  const sorted = useMemo(() => {
    const needle = search.trim().toLowerCase();
    const filtered = entries.filter((e) => {
      if (mode === "rankedSolo" && role !== null && e.role !== role) {
        return false;
      }
      if (needle) {
        const champ = catalog.champions.get(e.championId);
        const name = champ?.name.toLowerCase() ?? "";
        if (!name.includes(needle)) return false;
      }
      return true;
    });
    filtered.sort((a, b) => {
      let cmp = 0;
      switch (sortField) {
        case "tier":
          cmp = (TIER_ORDER[a.tier] ?? 9) - (TIER_ORDER[b.tier] ?? 9);
          if (cmp === 0) cmp = (b.winRate ?? 0) - (a.winRate ?? 0);
          break;
        case "winRate":
          cmp = (b.winRate ?? 0) - (a.winRate ?? 0);
          break;
        case "pickRate":
          cmp = (b.pickRate ?? 0) - (a.pickRate ?? 0);
          break;
        case "banRate":
          cmp = (b.banRate ?? 0) - (a.banRate ?? 0);
          break;
        case "matches":
          cmp = b.matches - a.matches;
          break;
      }
      return sortAsc ? cmp : -cmp;
    });
    return filtered;
  }, [entries, mode, role, search, catalog.champions, sortField, sortAsc]);

  const top3 = useMemo(() => sorted.slice(0, 3), [sorted]);

  const groupedByTier = useMemo(() => {
    const map = new Map<Tier, TierListEntry_Serialize[]>();
    for (const t of TIERS) map.set(t, []);
    for (const e of sorted) {
      const list = map.get(e.tier);
      if (list) list.push(e);
    }
    return map;
  }, [sorted]);

  const handleSort = (field: SortField) => {
    if (sortField === field) {
      setSortAsc(!sortAsc);
    } else {
      setSortField(field);
      setSortAsc(field === "tier");
    }
  };

  const activeRankLabel =
    RANKS.find((r) => r.value === rank)?.label ?? "Emerald+";

  return (
    <div className="relative flex h-full flex-col overflow-hidden bg-[#09090b]">
      <div
        aria-hidden="true"
        className="dither-grain pointer-events-none fixed inset-0 z-0 opacity-45"
      />
      <div className="relative z-10 mx-auto flex h-full w-full max-w-[1260px] flex-col gap-3.5 overflow-hidden px-6 pt-5 pb-4">
        {/* Top Row: Title + Live Patch Pill + Queue Tabs + Table/Board Switch */}
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex flex-wrap items-center gap-3">
            <h1 className="font-display text-[24px] font-bold tracking-[-0.03em] text-white">
              Tier List
            </h1>

            <span className="inline-flex items-center gap-1.5 rounded-lg border border-[#4ade80]/25 bg-[#0e0f14]/85 px-2.5 py-1 text-[11px] font-semibold text-[#86efac] backdrop-blur-md">
              <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-[#4ade80] shadow-[0_0_8px_#4ade80]" />
              Patch {catalog.patch}
              {mode === "rankedSolo" ? ` · ${activeRankLabel}` : ""}
            </span>
          </div>

          <div className="flex flex-wrap items-center gap-2.5">
            <div className="inline-flex items-center rounded-lg border border-white/[0.08] bg-[#0e0f14]/85 p-0.5 backdrop-blur-md">
              {MODES.map((m) => {
                const active = mode === m;
                return (
                  <button
                    key={m}
                    onClick={() => {
                      if (mode !== m) playUiTick();
                      onModeChange(m);
                    }}
                    className={`tactile-press rounded-md px-3 py-1 text-xs font-semibold ${
                      active
                        ? "bg-[#f4f4f6] text-[#09090b]"
                        : "text-[#84899e] hover:text-white"
                    }`}
                  >
                    {modeLabel(m)}
                  </button>
                );
              })}
            </div>

            <div className="inline-flex items-center rounded-lg border border-white/[0.08] bg-[#0e0f14]/85 p-0.5 backdrop-blur-md">
              <button
                onClick={() => {
                  if (viewStyle !== "table") playUiTick();
                  setViewStyle("table");
                }}
                className={`tactile-press inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-semibold ${
                  viewStyle === "table"
                    ? "bg-[#f4f4f6] text-[#09090b]"
                    : "text-[#84899e] hover:text-white"
                }`}
              >
                <List className="h-3.5 w-3.5" />
                Table
              </button>
              <button
                onClick={() => {
                  if (viewStyle !== "board") playUiTick();
                  setViewStyle("board");
                }}
                className={`tactile-press inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-semibold ${
                  viewStyle === "board"
                    ? "bg-[#f4f4f6] text-[#09090b]"
                    : "text-[#84899e] hover:text-white"
                }`}
              >
                <LayoutGrid className="h-3.5 w-3.5" />
                Board
              </button>
            </div>
          </div>
        </div>

        <div className="dither-rule shrink-0" />

        {/* Top 3 Meta Spotlight Strip */}
        {top3.length >= 3 && !search.trim() && (
          <div
            className={`grid grid-cols-1 gap-2.5 transition-opacity duration-150 sm:grid-cols-3 ${
              loading ? "opacity-65" : "opacity-100"
            }`}
          >
            {top3.map((entry, idx) => {
              const champ = catalog.champions.get(entry.championId);
              const wr = entry.winRate ?? 50;
              const delta = wr - 50;
              const ring = TIER_RING[entry.tier];
              const rankPillClass =
                idx === 0
                  ? "bg-gradient-to-br from-[#f6d78a] to-[#c79338] text-[#1b1304]"
                  : idx === 1
                  ? "bg-gradient-to-br from-[#e2e8f0] to-[#94a3b8] text-[#0f172a]"
                  : "bg-gradient-to-br from-[#f0b48f] to-[#b4693e] text-[#1e0f07]";

              return (
                <button
                  key={`spot-${entry.championId}-${entry.role ?? "any"}`}
                  onClick={() => {
                    playBuildSelect();
                    onSelectChampion(entry.championId, entry.role);
                  }}
                  className="surface-panel tactile-press group relative overflow-hidden rounded-xl px-3.5 py-2.5 text-left hover:-translate-y-0.5 hover:border-white/[0.24] hover:shadow-[0_12px_28px_rgba(0,0,0,0.5)]"
                >
                  {champ?.key && (
                    <div
                      className="pointer-events-none absolute inset-0 bg-cover bg-[center_22%] opacity-[0.14] saturate-125 transition-all duration-300 group-hover:scale-105 group-hover:opacity-[0.22]"
                      style={{
                        backgroundImage: `url('${champSplashUrl(champ.key)}')`,
                      }}
                    />
                  )}
                  <div className="pointer-events-none absolute inset-0 bg-gradient-to-r from-[#101117]/95 via-[#101117]/75 to-[#101117]/90" />

                  <div className="relative z-10 flex items-center gap-3">
                    <div className="relative h-11 w-11 shrink-0">
                      <span
                        className={`absolute -left-1.5 -top-1.5 z-20 rounded px-1.5 py-0.5 font-mono text-[9.5px] font-extrabold leading-none shadow-md ${rankPillClass}`}
                      >
                        #{idx + 1}
                      </span>
                      <div
                        className="h-full w-full overflow-hidden rounded-lg bg-[#1b1d26]"
                        style={{
                          border: `1.5px solid ${ring.border}`,
                          boxShadow: `0 4px 12px rgba(0,0,0,0.45), 0 0 12px ${ring.glow}`,
                        }}
                      >
                        {champ?.iconUrl && (
                          <img
                            src={champ.iconUrl}
                            alt={champ.name}
                            className="h-full w-full scale-[1.08] object-cover transition-transform duration-200 group-hover:scale-[1.14]"
                            loading="lazy"
                          />
                        )}
                      </div>
                      {entry.role && (
                        <span className="absolute -bottom-1 -right-1 z-20 flex h-[18px] w-[18px] items-center justify-center rounded-md border border-white/[0.16] bg-[#111218] text-[#d4d4d8] shadow">
                          <RoleIcon role={entry.role} className="h-3 w-3" />
                        </span>
                      )}
                    </div>

                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-2">
                        <span className="font-display truncate text-[14.5px] font-bold tracking-[-0.01em] text-white">
                          {champ?.name ?? `#${entry.championId}`}
                        </span>
                        <span
                          className={`font-display font-mono text-[14px] font-bold tabular-nums ${
                            delta >= 0
                              ? "text-[#4ade80] drop-shadow-[0_0_10px_rgba(74,222,128,0.3)]"
                              : "text-[#f87171]"
                          }`}
                        >
                          {fmtPct(entry.winRate)}
                        </span>
                      </div>
                      <div className="mt-1 flex items-center justify-between gap-2 text-[11px] text-[#8b8d98]">
                        <span className="truncate">
                          {entry.role ? `${roleLabel(entry.role)} · ` : ""}
                          {entry.tier} Tier
                        </span>
                        <span
                          className={`rounded px-1.5 py-0.5 font-mono text-[10px] font-semibold tabular-nums ${
                            delta >= 0
                              ? "bg-[#4ade80]/12 text-[#86efac]"
                              : "bg-[#f87171]/12 text-[#fca5a5]"
                          }`}
                        >
                          {delta >= 0 ? "+" : ""}
                          {delta.toFixed(1)}%
                        </span>
                      </div>
                    </div>
                  </div>
                </button>
              );
            })}
          </div>
        )}

        {/* Unified Filter Dock */}
        <div className="surface-panel flex flex-wrap items-center justify-between gap-2.5 rounded-xl px-2.5 py-2">
          <div className="flex flex-wrap items-center gap-2">
            {mode === "rankedSolo" && (
              <div className="inline-flex items-center rounded-lg border border-white/[0.07] bg-white/[0.03] p-0.5">
                {ROLES.map((r) => {
                  const active = role === r;
                  return (
                    <button
                      key={r ?? "all"}
                      onClick={() => setRole(r)}
                      title={r ? roleLabel(r) : "All Roles"}
                      className={`inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 text-[11.5px] font-medium transition-all duration-150 ${
                        active
                          ? "bg-white/[0.11] text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.12)]"
                          : "text-[#7c7f8c] hover:bg-white/[0.04] hover:text-[#e4e4e7]"
                      }`}
                    >
                      <RoleIcon role={r ?? "all"} className="h-3.5 w-3.5" />
                      <span className="hidden sm:inline">
                        {r ? roleShort(r) : "All"}
                      </span>
                    </button>
                  );
                })}
              </div>
            )}

            {mode === "rankedSolo" && (
              <div ref={rankDropdownRef} className="relative">
                <button
                  type="button"
                  onClick={() => setRankMenuOpen((o) => !o)}
                  className={`inline-flex h-[32px] items-center gap-2 rounded-lg border bg-[#0e0f14] px-2.5 text-xs font-medium text-[#e4e4e7] transition-all duration-150 ${
                    rankMenuOpen
                      ? "border-[#e6b968]/50 shadow-[0_0_0_3px_rgba(230,185,104,0.1)]"
                      : "border-white/[0.08] hover:border-white/[0.18]"
                  }`}
                >
                  <RankEmblem rank={rank} className="h-5 w-5" />
                  <span>{activeRankLabel}</span>
                  <ChevronDown
                    className={`h-3.5 w-3.5 text-[#8b8d98] transition-transform duration-150 ${
                      rankMenuOpen ? "rotate-180 text-white" : ""
                    }`}
                  />
                </button>

                {rankMenuOpen && (
                  <div className="absolute left-0 top-[calc(100%+6px)] z-40 w-44 overflow-hidden rounded-xl border border-white/[0.1] bg-[#14151c]/98 p-1 shadow-[0_14px_34px_rgba(0,0,0,0.65)] backdrop-blur-xl">
                    {RANKS.map((r) => {
                      const active = rank === r.value;
                      return (
                        <button
                          key={r.value}
                          type="button"
                          onClick={() => {
                            setRank(r.value);
                            setRankMenuOpen(false);
                          }}
                          className={`flex w-full items-center justify-between gap-2 rounded-lg px-2.5 py-2 text-left text-xs font-medium transition-colors duration-100 ${
                            active
                              ? "bg-white/[0.09] text-white"
                              : "text-[#b4b6c2] hover:bg-white/[0.05] hover:text-white"
                          }`}
                        >
                          <span className="inline-flex items-center gap-2">
                            <RankEmblem rank={r.value} className="h-5 w-5" />
                            <span>{r.label}</span>
                          </span>
                          {active && <Check className="h-3.5 w-3.5 text-[#e6b968]" />}
                        </button>
                      );
                    })}
                  </div>
                )}
              </div>
            )}
          </div>

          <div className="relative w-52">
            <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-[#6b6e7b]" />
            <input
              ref={searchInputRef}
              type="text"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Search champion..."
              className="h-[30px] w-full rounded-lg border border-white/[0.08] bg-[#0a0b0f]/80 pl-8 pr-7 text-xs text-[#f4f4f6] placeholder:text-[#636674] outline-none transition-all focus:border-[#e6b968]/50 focus:shadow-[0_0_0_3px_rgba(230,185,104,0.1)]"
            />
            <span className="pointer-events-none absolute right-2 top-1/2 -translate-y-1/2 rounded border border-white/[0.1] px-1 font-mono text-[9.5px] leading-[15px] text-[#636674]">
              /
            </span>
          </div>
        </div>

        {/* Content */}
        {loading && entries.length === 0 ? (
          <div className="flex flex-1 items-center justify-center text-xs text-[#71717a]">
            Loading tier list...
          </div>
        ) : sorted.length === 0 ? (
          <div className="flex flex-1 items-center justify-center text-xs text-[#71717a]">
            No champions match the current filter.
          </div>
        ) : viewStyle === "table" ? (
          <div
            className={`surface-deck flex-1 overflow-auto rounded-2xl transition-opacity duration-150 ${
              loading ? "opacity-65" : "opacity-100"
            }`}
          >
            <table className="w-full border-collapse text-left">
              <thead className="sticky top-0 z-20 border-b border-white/[0.065] bg-[#12141e]/95 text-[10px] font-bold uppercase tracking-[0.08em] text-[#7d8399] backdrop-blur-md">
                <tr>
                  <th className="w-14 px-3 py-3 text-center">#</th>
                  <th className="px-3 py-3">Champion</th>
                  <th className="px-3 py-3 text-center">
                    <button
                      onClick={() => handleSort("tier")}
                      className={`inline-flex items-center gap-1 uppercase transition-colors hover:text-white ${
                        sortField === "tier" ? "text-[#e4e4e7]" : ""
                      }`}
                    >
                      Tier{" "}
                      <ArrowUpDown
                        className={`h-3 w-3 ${
                          sortField === "tier" ? "text-[#e6b968]" : "opacity-50"
                        }`}
                      />
                    </button>
                  </th>
                  <th className="px-3 py-3 text-right">
                    <button
                      onClick={() => handleSort("winRate")}
                      className={`inline-flex items-center gap-1 uppercase transition-colors hover:text-white ${
                        sortField === "winRate" ? "text-[#e4e4e7]" : ""
                      }`}
                    >
                      Win Rate{" "}
                      <ArrowUpDown
                        className={`h-3 w-3 ${
                          sortField === "winRate" ? "text-[#e6b968]" : "opacity-50"
                        }`}
                      />
                    </button>
                  </th>
                  <th className="px-3 py-3 text-right">
                    <button
                      onClick={() => handleSort("pickRate")}
                      className={`inline-flex items-center gap-1 uppercase transition-colors hover:text-white ${
                        sortField === "pickRate" ? "text-[#e4e4e7]" : ""
                      }`}
                    >
                      Pick{" "}
                      <ArrowUpDown
                        className={`h-3 w-3 ${
                          sortField === "pickRate" ? "text-[#e6b968]" : "opacity-50"
                        }`}
                      />
                    </button>
                  </th>
                  {mode === "rankedSolo" && (
                    <th className="px-3 py-3 text-right">
                      <button
                        onClick={() => handleSort("banRate")}
                        className={`inline-flex items-center gap-1 uppercase transition-colors hover:text-white ${
                          sortField === "banRate" ? "text-[#e4e4e7]" : ""
                        }`}
                      >
                        Ban{" "}
                        <ArrowUpDown
                          className={`h-3 w-3 ${
                            sortField === "banRate" ? "text-[#e6b968]" : "opacity-50"
                          }`}
                        />
                      </button>
                    </th>
                  )}
                  {mode === "rankedSolo" && (
                    <th className="hidden px-3 py-3 text-center md:table-cell">
                      Counters
                    </th>
                  )}
                  <th className="px-3 py-3 text-right">
                    <button
                      onClick={() => handleSort("matches")}
                      className={`inline-flex items-center gap-1 uppercase transition-colors hover:text-white ${
                        sortField === "matches" ? "text-[#e4e4e7]" : ""
                      }`}
                    >
                      Games{" "}
                      <ArrowUpDown
                        className={`h-3 w-3 ${
                          sortField === "matches" ? "text-[#e6b968]" : "opacity-50"
                        }`}
                      />
                    </button>
                  </th>
                  <th className="w-8 px-2 py-3" />
                </tr>
              </thead>
              <tbody className="divide-y divide-white/[0.04] text-[13.5px]">
                {sorted.map((entry, idx) => {
                  const champ = catalog.champions.get(entry.championId);
                  const wr = entry.winRate ?? 50;
                  const pr = entry.pickRate ?? 0;
                  const br = entry.banRate ?? 0;
                  const diff = wr - 50;
                  const barW = Math.min(48, Math.abs(diff) * 6);
                  const ring = TIER_RING[entry.tier];
                  const trend = entry.trend ?? 0;
                  const isOp = entry.tier === "S+" && wr >= 53.0;
                  const rankBadgeClass =
                    idx === 0
                      ? "border border-[#e6b968]/35 bg-[#e6b968]/15 text-[#f6d78a]"
                      : idx === 1
                      ? "border border-slate-300/30 bg-slate-300/12 text-slate-200"
                      : idx === 2
                      ? "border border-[#d9895b]/30 bg-[#d9895b]/15 text-[#f0b48f]"
                      : "text-[#7c7f8c]";

                  return (
                    <tr
                      key={`${entry.championId}-${entry.role ?? "any"}`}
                      onClick={() => onSelectChampion(entry.championId, entry.role)}
                      className="group cursor-pointer transition-colors duration-150 hover:bg-gradient-to-r hover:from-white/[0.05] hover:to-white/[0.015]"
                    >
                      {/* Rank + Trend */}
                      <td className="px-3 py-2 text-center font-mono tabular-nums">
                        <div className="inline-flex flex-col items-center">
                          <span
                            className={`inline-flex h-[22px] w-[22px] items-center justify-center rounded-md text-[11px] font-bold ${rankBadgeClass}`}
                          >
                            {idx + 1}
                          </span>
                          {trend > 0 ? (
                            <span className="mt-0.5 text-[9px] leading-none text-[#4ade80]">
                              ▲{trend}
                            </span>
                          ) : trend < 0 ? (
                            <span className="mt-0.5 text-[9px] leading-none text-[#f87171]">
                              ▼{Math.abs(trend)}
                            </span>
                          ) : (
                            <span className="mt-0.5 text-[9px] leading-none text-[#525563]">
                              •
                            </span>
                          )}
                        </div>
                      </td>

                      {/* Champion with Square Icon + Floating Role Badge */}
                      <td className="px-3 py-2">
                        <div className="flex items-center gap-3">
                          <div className="relative h-10 w-10 shrink-0">
                            <div
                              className="h-10 w-10 overflow-hidden rounded-[10px] bg-[#1b1d26] transition-transform duration-200 group-hover:scale-105"
                              style={{
                                border: `1.5px solid ${ring.border}`,
                                boxShadow: `0 2px 10px rgba(0,0,0,0.4), 0 0 12px ${ring.glow}`,
                              }}
                            >
                              {champ?.iconUrl ? (
                                <img
                                  src={champ.iconUrl}
                                  alt={champ.name}
                                  className="h-full w-full scale-[1.08] object-cover"
                                  loading="lazy"
                                />
                              ) : null}
                            </div>
                            {mode === "rankedSolo" && entry.role && (
                              <span
                                title={roleLabel(entry.role)}
                                className="absolute -bottom-1 -right-1 flex h-[17px] w-[17px] items-center justify-center rounded-[5px] border border-white/[0.16] bg-[#111218] text-[#d4d4d8] shadow-[0_2px_5px_rgba(0,0,0,0.65)]"
                              >
                                <RoleIcon role={entry.role} className="h-2.5 w-2.5" />
                              </span>
                            )}
                          </div>

                          <div className="min-w-0">
                            <div className="flex items-center gap-1.5">
                              <span className="truncate text-[13.5px] font-semibold text-[#f4f4f6] transition-colors group-hover:text-white">
                                {champ?.name ?? `#${entry.championId}`}
                              </span>
                              {isOp && (
                                <span className="rounded border border-orange-400/35 bg-gradient-to-br from-orange-400/20 to-red-500/20 px-1.5 py-px text-[9px] font-extrabold tracking-wide text-orange-300">
                                  OP
                                </span>
                              )}
                            </div>
                            {champ?.tags[0] && (
                              <div className="text-[10.5px] text-[#717482]">
                                {champ.tags.slice(0, 2).join(" · ")}
                              </div>
                            )}
                          </div>
                        </div>
                      </td>

                      {/* Tier Shield */}
                      <td className="px-3 py-2 text-center">
                        <TierShield tier={entry.tier} size="md" />
                      </td>

                      {/* Win Rate + Diverging Bar */}
                      <td className="px-3 py-2 text-right font-mono tabular-nums">
                        <div className="inline-flex flex-col items-end gap-1">
                          <span
                            className={`text-[13px] font-bold ${
                              diff >= 2.0
                                ? "text-[#4ade80] drop-shadow-[0_0_10px_rgba(74,222,128,0.28)]"
                                : diff >= 1.0
                                ? "text-[#4ade80]"
                                : diff <= -1.0
                                ? "text-[#f87171]"
                                : "text-[#e4e4e7]"
                            }`}
                          >
                            {fmtPct(entry.winRate)}
                          </span>
                          <div className="relative h-1 w-[68px] overflow-hidden rounded-full bg-white/[0.075]">
                            <span className="absolute bottom-0 left-1/2 top-0 w-px bg-white/30" />
                            <span
                              className="absolute bottom-0 top-0 rounded-full"
                              style={
                                diff >= 0
                                  ? {
                                      left: "50%",
                                      width: `${barW}%`,
                                      background:
                                        "linear-gradient(90deg, #22c55e, #4ade80)",
                                    }
                                  : {
                                      right: "50%",
                                      width: `${barW}%`,
                                      background: "#f87171",
                                    }
                              }
                            />
                          </div>
                        </div>
                      </td>

                      {/* Pick Rate + Micro Bar */}
                      <td className="px-3 py-2 text-right font-mono tabular-nums">
                        <div className="inline-flex flex-col items-end gap-1">
                          <span className="text-[12.5px] font-medium text-[#d4d4d8]">
                            {fmtPct(entry.pickRate)}
                          </span>
                          <div className="h-[3px] w-11 overflow-hidden rounded-full bg-white/[0.06]">
                            <div
                              className="h-full rounded-full bg-[#60a5fa]"
                              style={{ width: `${Math.min(100, pr * 8.5)}%` }}
                            />
                          </div>
                        </div>
                      </td>

                      {/* Ban Rate + Warning/Danger Micro Bar */}
                      {mode === "rankedSolo" && (
                        <td className="px-3 py-2 text-right font-mono tabular-nums">
                          <div className="inline-flex flex-col items-end gap-1">
                            <span
                              className={`text-[12.5px] ${
                                br >= 20
                                  ? "font-semibold text-[#fb7185]"
                                  : br >= 12
                                  ? "font-semibold text-[#fbbf24]"
                                  : "font-medium text-[#a1a1aa]"
                              }`}
                            >
                              {fmtPct(entry.banRate)}
                            </span>
                            <div className="h-[3px] w-11 overflow-hidden rounded-full bg-white/[0.06]">
                              <div
                                className="h-full rounded-full"
                                style={{
                                  width: `${Math.min(100, br * 3.8)}%`,
                                  backgroundColor:
                                    br >= 20
                                      ? "#fb7185"
                                      : br >= 12
                                      ? "#fbbf24"
                                      : "#717482",
                                }}
                              />
                            </div>
                          </div>
                        </td>
                      )}

                      {/* Counters */}
                      {mode === "rankedSolo" && (
                        <td className="hidden px-3 py-2 text-center md:table-cell">
                          {entry.counters && entry.counters.length > 0 ? (
                            <div className="inline-flex items-center gap-1">
                              {entry.counters.slice(0, 3).map((cid) => {
                                const counterChamp = catalog.champions.get(cid);
                                if (!counterChamp) return null;
                                return (
                                  <button
                                    key={cid}
                                    type="button"
                                    onMouseEnter={(e) =>
                                      tooltip.show(e, {
                                        title: counterChamp.name,
                                        subtitle: "Hard Counter",
                                        description: "Click to open build & matchup details",
                                        iconUrl: counterChamp.iconUrl,
                                      })
                                    }
                                    onMouseMove={tooltip.move}
                                    onMouseLeave={tooltip.hide}
                                    onClick={(e) => {
                                      e.stopPropagation();
                                      tooltip.hide();
                                      onSelectChampion(cid, entry.role);
                                    }}
                                    className="h-6 w-6 overflow-hidden rounded-md border-[1.5px] border-[#f87171]/45 bg-[#161925] transition-transform duration-150 hover:scale-115 hover:border-[#f87171]"
                                  >
                                    <img
                                      src={counterChamp.iconUrl}
                                      alt={counterChamp.name}
                                      className="h-full w-full scale-[1.12] object-cover"
                                      loading="lazy"
                                    />
                                  </button>
                                );
                              })}
                            </div>
                          ) : (
                            <span className="text-xs text-[#525563]">—</span>
                          )}
                        </td>
                      )}

                      {/* Matches */}
                      <td className="px-3 py-2 text-right font-mono text-xs text-[#8b8d98] tabular-nums">
                        {fmtInt(entry.matches)}
                      </td>

                      {/* Chevron */}
                      <td className="px-2 py-2 text-right">
                        <ChevronRight className="inline h-4 w-4 text-[#525563] transition-transform duration-150 group-hover:translate-x-0.5 group-hover:text-white" />
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        ) : (
          /* Refined Tier Board View */
          <div
            className={`flex-1 space-y-3 overflow-y-auto pr-1 pb-4 transition-opacity duration-150 ${
              loading ? "opacity-65" : "opacity-100"
            }`}
          >
            {TIERS.map((tier) => {
              const tierEntries = groupedByTier.get(tier) ?? [];
              if (tierEntries.length === 0) return null;
              const accent = tierAccentHex(tier);
              const ring = TIER_RING[tier];
              return (
                <div
                  key={tier}
                  className="surface-panel flex flex-col overflow-hidden rounded-2xl md:flex-row"
                >
                  {/* Left Crest Rail */}
                  <div
                    className="relative flex shrink-0 items-center justify-center gap-2 border-b border-white/[0.06] bg-white/[0.02] px-5 py-4 md:w-24 md:flex-col md:border-b-0 md:border-r"
                    style={{ boxShadow: `inset 3px 0 0 ${accent}` }}
                  >
                    <TierShield tier={tier} size="lg" />
                    <span className="font-mono text-[11px] text-[#717482]">
                      {tierEntries.length}
                    </span>
                  </div>

                  {/* Right Champion Cards */}
                  <div className="grid flex-1 grid-cols-2 gap-2.5 p-3 sm:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5">
                    {tierEntries.map((entry) => {
                      const champ = catalog.champions.get(entry.championId);
                      const wr = entry.winRate ?? 50;
                      return (
                        <button
                          key={`${entry.championId}-${entry.role ?? "any"}`}
                          onClick={() => onSelectChampion(entry.championId, entry.role)}
                          className="group flex items-center gap-3 rounded-xl border border-white/[0.055] bg-white/[0.025] p-2.5 text-left transition-all duration-150 hover:-translate-y-0.5 hover:border-white/[0.16] hover:bg-white/[0.06]"
                        >
                          <div className="relative h-11 w-11 shrink-0">
                            <div
                              className="h-full w-full overflow-hidden rounded-[10px] bg-[#1b1d26]"
                              style={{
                                border: `1.5px solid ${ring.border}`,
                                boxShadow: `0 2px 10px rgba(0,0,0,0.4), 0 0 10px ${ring.glow}`,
                              }}
                            >
                              {champ?.iconUrl && (
                                <img
                                  src={champ.iconUrl}
                                  alt={champ.name}
                                  className="h-full w-full scale-[1.08] object-cover transition-transform duration-200 group-hover:scale-[1.14]"
                                  loading="lazy"
                                />
                              )}
                            </div>
                            {mode === "rankedSolo" && entry.role && (
                              <span className="absolute -bottom-1 -right-1 flex h-[18px] w-[18px] items-center justify-center rounded-md border border-white/[0.16] bg-[#111218] text-[#d4d4d8] shadow">
                                <RoleIcon role={entry.role} className="h-2.5 w-2.5" />
                              </span>
                            )}
                          </div>

                          <div className="min-w-0 flex-1">
                            <div className="truncate text-[13px] font-semibold text-[#f2f2f3] group-hover:text-white">
                              {champ?.name ?? `#${entry.championId}`}
                            </div>
                            <div className="mt-0.5 font-mono text-xs tabular-nums">
                              <span
                                className={
                                  wr >= 52.0
                                    ? "font-semibold text-[#4ade80]"
                                    : wr <= 48.8
                                    ? "text-[#f87171]"
                                    : "text-[#d4d4d8]"
                                }
                              >
                                {fmtPct(entry.winRate)}
                              </span>
                              <span className="ml-1 text-[10px] text-[#636674]">
                                WR
                              </span>
                            </div>
                          </div>
                        </button>
                      );
                    })}
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>

      <GameTooltip state={tooltip.state} />
    </div>
  );
}
