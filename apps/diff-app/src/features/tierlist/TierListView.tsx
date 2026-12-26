import { useEffect, useMemo, useState } from "react";
import {
  ArrowUpDown,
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
import { RoleIcon } from "../../components/RoleIcon";
import { TierShield } from "../../components/TierShield";
import type { CatalogIndex } from "../../lib/catalog";
import {
  champSplashUrl,
  fmtInt,
  fmtPct,
  modeLabel,
  roleLabel,
  tierAccentHex,
} from "../../lib/format";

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

export function TierListView({
  catalog,
  mode,
  onModeChange,
  onSelectChampion,
}: TierListViewProps) {
  const [role, setRole] = useState<Role | null>(null);
  const [rank, setRank] = useState<RankTier>("emeraldPlus");
  const [search, setSearch] = useState("");
  const [viewStyle, setViewStyle] = useState<ViewStyle>("table");
  const [entries, setEntries] = useState<TierListEntry_Serialize[]>([]);
  const [sortField, setSortField] = useState<SortField>("tier");
  const [sortAsc, setSortAsc] = useState(true);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    let active = true;
    setLoading(true);
    commands
      .getTierList({
        mode,
        role: mode === "rankedSolo" ? role : null,
        rank,
        search: search.trim() ? search.trim() : null,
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
  }, [mode, role, rank, search]);

  const sorted = useMemo(() => {
    const copy = [...entries];
    copy.sort((a, b) => {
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
    return copy;
  }, [entries, sortField, sortAsc]);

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

  return (
    <div className="flex h-full flex-col overflow-hidden">
      <div className="mx-auto flex h-full w-full max-w-[1220px] flex-col gap-5 overflow-hidden px-6 pt-6 pb-4">
        {/* Top Row: Title + Queue Tabs + Table/Grid Switch */}
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div className="flex flex-wrap items-center gap-4">
            <h1 className="text-xl font-semibold tracking-tight text-white">
              Tier List
            </h1>

            <div className="inline-flex items-center rounded-lg border border-white/[0.06] bg-[#141418] p-1">
              {MODES.map((m) => {
                const active = mode === m;
                return (
                  <button
                    key={m}
                    onClick={() => onModeChange(m)}
                    className={`rounded-md px-3 py-1.5 text-xs font-medium transition-all duration-150 ${
                      active
                        ? "bg-[#23232b] text-white shadow-sm"
                        : "text-[#8e8e98] hover:text-[#e4e4e7]"
                    }`}
                  >
                    {modeLabel(m)}
                  </button>
                );
              })}
            </div>
          </div>

          <div className="inline-flex items-center rounded-lg border border-white/[0.06] bg-[#141418] p-1">
            <button
              onClick={() => setViewStyle("table")}
              className={`inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium transition-all duration-150 ${
                viewStyle === "table"
                  ? "bg-[#23232b] text-white"
                  : "text-[#8e8e98] hover:text-[#e4e4e7]"
              }`}
            >
              <List className="h-3.5 w-3.5" />
              Table
            </button>
            <button
              onClick={() => setViewStyle("board")}
              className={`inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium transition-all duration-150 ${
                viewStyle === "board"
                  ? "bg-[#23232b] text-white"
                  : "text-[#8e8e98] hover:text-[#e4e4e7]"
              }`}
            >
              <LayoutGrid className="h-3.5 w-3.5" />
              Board
            </button>
          </div>
        </div>

        {/* Filter Bar */}
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex flex-wrap items-center gap-2.5">
            {mode === "rankedSolo" && (
              <div className="inline-flex items-center rounded-lg border border-white/[0.06] bg-[#141418] p-1">
                {ROLES.map((r) => {
                  const active = role === r;
                  return (
                    <button
                      key={r ?? "all"}
                      onClick={() => setRole(r)}
                      title={r ? roleLabel(r) : "All Roles"}
                      className={`inline-flex items-center gap-1.5 rounded-md px-2.5 py-1.5 text-xs font-medium transition-all duration-150 ${
                        active
                          ? "bg-[#23232b] text-white"
                          : "text-[#71717a] hover:text-[#d4d4d8]"
                      }`}
                    >
                      <RoleIcon role={r ?? "all"} className="h-3.5 w-3.5" />
                      <span className="hidden sm:inline">
                        {r ? roleLabel(r) : "All"}
                      </span>
                    </button>
                  );
                })}
              </div>
            )}

            {mode === "rankedSolo" && (
              <select
                value={rank}
                onChange={(e) => setRank(e.target.value as RankTier)}
                className="h-[34px] rounded-lg border border-white/[0.07] bg-[#141418] px-3 text-xs font-medium text-[#e4e4e7] outline-none transition-colors hover:border-white/[0.15] focus:border-white/25"
              >
                {RANKS.map((r) => (
                  <option key={r.value} value={r.value} className="bg-[#141418]">
                    {r.label}
                  </option>
                ))}
              </select>
            )}
          </div>

          <div className="relative w-60">
            <Search className="pointer-events-none absolute left-3 top-2.5 h-3.5 w-3.5 text-[#71717a]" />
            <input
              type="text"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Search champion..."
              className="h-[34px] w-full rounded-lg border border-white/[0.07] bg-[#141418] pl-9 pr-3 text-xs text-[#f2f2f3] placeholder:text-[#71717a] outline-none transition-colors focus:border-white/25"
            />
          </div>
        </div>

        {/* Content */}
        {loading ? (
          <div className="flex flex-1 items-center justify-center text-xs text-[#71717a]">
            Loading tier list...
          </div>
        ) : sorted.length === 0 ? (
          <div className="flex flex-1 items-center justify-center text-xs text-[#71717a]">
            No champions match the current filter.
          </div>
        ) : viewStyle === "table" ? (
          /* dpm.lol-inspired Table: Wide splash-crop portraits + TierShield emblems */
          <div className="flex-1 overflow-auto rounded-2xl border border-white/[0.06] bg-[#131317]">
            <table className="w-full border-collapse text-left">
              <thead className="sticky top-0 z-10 border-b border-white/[0.06] bg-[#131317]/95 text-[11px] font-medium text-[#71717a] backdrop-blur">
                <tr>
                  <th className="w-14 px-4 py-3.5 text-center">Rank</th>
                  <th className="px-4 py-3.5">Champion</th>
                  {mode === "rankedSolo" && (
                    <th className="px-4 py-3.5 text-center">Role</th>
                  )}
                  <th className="px-4 py-3.5 text-center">
                    <button
                      onClick={() => handleSort("tier")}
                      className="inline-flex items-center gap-1 transition-colors hover:text-white"
                    >
                      Tier <ArrowUpDown className="h-3 w-3" />
                    </button>
                  </th>
                  <th className="px-4 py-3.5 text-right">
                    <button
                      onClick={() => handleSort("winRate")}
                      className="inline-flex items-center gap-1 transition-colors hover:text-white"
                    >
                      Win Rate <ArrowUpDown className="h-3 w-3" />
                    </button>
                  </th>
                  <th className="px-4 py-3.5 text-right">
                    <button
                      onClick={() => handleSort("pickRate")}
                      className="inline-flex items-center gap-1 transition-colors hover:text-white"
                    >
                      Pick Rate <ArrowUpDown className="h-3 w-3" />
                    </button>
                  </th>
                  {mode === "rankedSolo" && (
                    <th className="px-4 py-3.5 text-right">
                      <button
                        onClick={() => handleSort("banRate")}
                        className="inline-flex items-center gap-1 transition-colors hover:text-white"
                      >
                        Ban Rate <ArrowUpDown className="h-3 w-3" />
                      </button>
                    </th>
                  )}
                  <th className="px-4 py-3.5 text-right">
                    <button
                      onClick={() => handleSort("matches")}
                      className="inline-flex items-center gap-1 transition-colors hover:text-white"
                    >
                      Matches <ArrowUpDown className="h-3 w-3" />
                    </button>
                  </th>
                  <th className="w-10 px-3 py-3.5" />
                </tr>
              </thead>
              <tbody className="divide-y divide-white/[0.045] text-[13.5px]">
                {sorted.map((entry, idx) => {
                  const champ = catalog.champions.get(entry.championId);
                  const wr = entry.winRate ?? 50;
                  const diff = wr - 50;
                  const barW = Math.min(48, Math.abs(diff) * 9);
                  return (
                    <tr
                      key={`${entry.championId}-${entry.role ?? "any"}`}
                      onClick={() => onSelectChampion(entry.championId, entry.role)}
                      className="group cursor-pointer transition-colors duration-150 hover:bg-white/[0.035]"
                    >
                      <td className="px-4 py-2.5 text-center font-mono text-xs text-[#71717a] tabular-nums">
                        {idx + 1}
                      </td>
                      <td className="px-4 py-2.5">
                        <div className="flex items-center gap-3.5">
                          {/* Wide horizontal splash-crop portrait like dpm.lol */}
                          <div className="h-10 w-16 shrink-0 overflow-hidden rounded-lg border border-white/[0.09] bg-[#1a1a20]">
                            {champ?.key ? (
                              <img
                                src={champSplashUrl(champ.key)}
                                alt={champ.name}
                                className="h-full w-full object-cover object-[center_22%] transition-transform duration-200 group-hover:scale-110"
                                loading="lazy"
                              />
                            ) : champ?.iconUrl ? (
                              <img
                                src={champ.iconUrl}
                                alt={champ.name}
                                className="h-full w-full object-cover"
                                loading="lazy"
                              />
                            ) : null}
                          </div>
                          <div className="min-w-0">
                            <div className="truncate font-semibold text-[#f2f2f3] transition-colors group-hover:text-white">
                              {champ?.name ?? `#${entry.championId}`}
                            </div>
                            {champ?.tags[0] && (
                              <div className="text-[11px] text-[#71717a]">
                                {champ.tags.slice(0, 2).join(" · ")}
                              </div>
                            )}
                          </div>
                        </div>
                      </td>
                      {mode === "rankedSolo" && (
                        <td className="px-4 py-2.5 text-center">
                          <div
                            title={entry.role ? roleLabel(entry.role) : "Any"}
                            className="inline-flex flex-col items-center gap-0.5 text-[#a1a1aa]"
                          >
                            {entry.role && <RoleIcon role={entry.role} className="h-4 w-4" />}
                            <span className="text-[10px] text-[#71717a]">
                              {entry.role ? roleLabel(entry.role) : "—"}
                            </span>
                          </div>
                        </td>
                      )}
                      <td className="px-4 py-2.5 text-center">
                        <TierShield tier={entry.tier} size="md" />
                      </td>
                      <td className="px-4 py-2.5 text-right font-mono tabular-nums">
                        <div className="flex flex-col items-end gap-1.5">
                          <span
                            className={`text-[13.5px] font-semibold ${
                              diff >= 1.5
                                ? "text-[#4ade80]"
                                : diff <= -1.0
                                ? "text-[#e57373]"
                                : "text-[#f2f2f3]"
                            }`}
                          >
                            {fmtPct(entry.winRate)}
                          </span>
                          <div className="relative h-1 w-20 overflow-hidden rounded-full bg-white/[0.07]">
                            <span className="absolute bottom-0 left-1/2 top-0 w-px bg-white/25" />
                            <span
                              className={`absolute bottom-0 top-0 rounded-full ${
                                diff >= 0 ? "bg-[#4ade80]" : "bg-[#e57373]"
                              }`}
                              style={
                                diff >= 0
                                  ? { left: "50%", width: `${barW}%` }
                                  : { right: "50%", width: `${barW}%` }
                              }
                            />
                          </div>
                        </div>
                      </td>
                      <td className="px-4 py-2.5 text-right font-mono text-[13px] text-[#d4d4d8] tabular-nums">
                        {fmtPct(entry.pickRate)}
                      </td>
                      {mode === "rankedSolo" && (
                        <td className="px-4 py-2.5 text-right font-mono text-[13px] text-[#a1a1aa] tabular-nums">
                          {fmtPct(entry.banRate)}
                        </td>
                      )}
                      <td className="px-4 py-2.5 text-right font-mono text-xs text-[#71717a] tabular-nums">
                        {fmtInt(entry.matches)}
                      </td>
                      <td className="px-3 py-2.5 text-right">
                        <ChevronRight className="inline h-4 w-4 text-[#52525b] transition-transform duration-150 group-hover:translate-x-0.5 group-hover:text-white" />
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        ) : (
          /* Spacious Blitz-inspired Tier Board (TierShield crest + clean breathable cards) */
          <div className="flex-1 space-y-4 overflow-y-auto pr-1 pb-4">
            {TIERS.map((tier) => {
              const tierEntries = groupedByTier.get(tier) ?? [];
              if (tierEntries.length === 0) return null;
              const accent = tierAccentHex(tier);
              return (
                <div
                  key={tier}
                  className="flex flex-col overflow-hidden rounded-2xl border border-white/[0.06] bg-[#131317] md:flex-row"
                >
                  {/* Left Crest Block */}
                  <div
                    className="relative flex shrink-0 items-center justify-center gap-2 border-b border-white/[0.06] bg-[#17171c] px-5 py-4 md:w-24 md:flex-col md:border-b-0 md:border-r"
                    style={{ boxShadow: `inset 3px 0 0 ${accent}` }}
                  >
                    <TierShield tier={tier} size="lg" />
                    <span className="font-mono text-[11px] text-[#71717a]">
                      {tierEntries.length}
                    </span>
                  </div>

                  {/* Right Breathable Champion Cards */}
                  <div className="grid flex-1 grid-cols-2 gap-2.5 p-3.5 sm:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5">
                    {tierEntries.map((entry) => {
                      const champ = catalog.champions.get(entry.championId);
                      const wr = entry.winRate ?? 50;
                      return (
                        <button
                          key={`${entry.championId}-${entry.role ?? "any"}`}
                          onClick={() => onSelectChampion(entry.championId, entry.role)}
                          className="group flex items-center gap-3 rounded-xl border border-white/[0.05] bg-[#18181e]/70 p-2.5 text-left transition-all duration-150 hover:-translate-y-0.5 hover:border-white/[0.16] hover:bg-[#1e1e26]"
                        >
                          <div className="relative h-12 w-12 shrink-0">
                            <div
                              className="h-full w-full overflow-hidden rounded-lg border-2 bg-[#1c1c22]"
                              style={{ borderColor: `${accent}88` }}
                            >
                              {champ?.iconUrl && (
                                <img
                                  src={champ.iconUrl}
                                  alt={champ.name}
                                  className="h-full w-full object-cover transition-transform duration-200 group-hover:scale-105"
                                  loading="lazy"
                                />
                              )}
                            </div>
                            {entry.role && (
                              <span className="absolute -bottom-1 -right-1 flex h-5 w-5 items-center justify-center rounded-md border border-white/[0.15] bg-[#0e0e10] text-[#d4d4d8]">
                                <RoleIcon role={entry.role} className="h-3 w-3" />
                              </span>
                            )}
                          </div>

                          <div className="min-w-0 flex-1">
                            <div className="truncate text-[13.5px] font-semibold text-[#f2f2f3] group-hover:text-white">
                              {champ?.name ?? `#${entry.championId}`}
                            </div>
                            <div className="mt-0.5 font-mono text-xs tabular-nums">
                              <span
                                className={
                                  wr >= 51.5
                                    ? "font-medium text-[#4ade80]"
                                    : wr <= 48.8
                                    ? "text-[#e57373]"
                                    : "text-[#d4d4d8]"
                                }
                              >
                                {fmtPct(entry.winRate)}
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
    </div>
  );
}
