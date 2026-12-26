import { useEffect, useMemo, useState } from "react";
import { Search, X } from "lucide-react";
import {
  commands,
  type AugmentId,
  type AugmentRarity,
  type AugmentRecommendation_Serialize,
  type ChampionId,
} from "../../bindings";
import { CommandPalette } from "../../components/CommandPalette";
import type { CatalogIndex } from "../../lib/catalog";
import { fmtPct, rarityBadgeClass, tierBadgeClass } from "../../lib/format";

interface AugmentsViewProps {
  catalog: CatalogIndex;
  selectedChampionId: ChampionId | null;
  detectedOptions: AugmentId[];
  onSelectChampionFilter: (id: ChampionId | null) => void;
}

const RARITIES: Array<AugmentRarity | "all"> = ["all", "prismatic", "gold", "silver"];

export function AugmentsView({
  catalog,
  selectedChampionId,
  detectedOptions,
  onSelectChampionFilter,
}: AugmentsViewProps) {
  const [rarity, setRarity] = useState<AugmentRarity | "all">("all");
  const [search, setSearch] = useState("");
  const [recs, setRecs] = useState<AugmentRecommendation_Serialize[]>([]);
  const [pickerOpen, setPickerOpen] = useState(false);

  useEffect(() => {
    let active = true;
    commands.getAugmentTierList(selectedChampionId).then((res) => {
      if (active) setRecs(res);
    });
    return () => {
      active = false;
    };
  }, [selectedChampionId]);

  const liveCards = useMemo(() => {
    if (detectedOptions.length === 0) return [];
    return detectedOptions
      .map((id) => recs.find((r) => r.augmentId === id))
      .filter((r): r is AugmentRecommendation_Serialize => Boolean(r))
      .slice(0, 3);
  }, [detectedOptions, recs]);

  const bestLiveWr = useMemo(
    () => liveCards.reduce((m, c) => Math.max(m, c.winRate ?? 0), -Infinity),
    [liveCards]
  );

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    return recs
      .filter((rec) => {
        if (rarity !== "all" && rec.rarity !== rarity) return false;
        if (!q) return true;
        const info = catalog.augments.get(rec.augmentId);
        const hay = `${info?.name ?? ""} ${info?.description ?? ""} ${
          rec.synergyNote ?? ""
        } ${(info?.tags ?? []).join(" ")}`.toLowerCase();
        return hay.includes(q);
      })
      .sort((a, b) => (b.deltaPp ?? -99) - (a.deltaPp ?? -99));
  }, [recs, rarity, search, catalog.augments]);

  const selectedChamp = selectedChampionId
    ? catalog.champions.get(selectedChampionId)
    : null;

  return (
    <div className="flex h-full flex-col overflow-hidden">
      <div className="mx-auto flex h-full w-full max-w-[1220px] flex-col gap-5 overflow-hidden px-6 pt-6 pb-4">
        {/* Header + Filters */}
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div className="flex items-center gap-4">
            <h1 className="text-xl font-semibold tracking-tight text-white">
              Augments
            </h1>

            <div className="inline-flex rounded-lg border border-white/[0.06] bg-[#141418] p-1">
              {RARITIES.map((r) => (
                <button
                  key={r}
                  onClick={() => setRarity(r)}
                  className={`rounded-md px-3 py-1 text-xs font-medium capitalize transition-all ${
                    rarity === r
                      ? "bg-[#23232a] text-white"
                      : "text-[#8e8e98] hover:text-[#e4e4e7]"
                  }`}
                >
                  {r}
                </button>
              ))}
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2.5">
            {selectedChamp ? (
              <div className="inline-flex h-[34px] items-center gap-2 rounded-lg border border-white/[0.12] bg-[#16161b] pl-1.5 pr-2">
                <img
                  src={selectedChamp.iconUrl}
                  alt={selectedChamp.name}
                  className="h-6 w-6 rounded object-cover"
                />
                <span className="text-xs font-medium text-white">{selectedChamp.name}</span>
                <button
                  onClick={() => onSelectChampionFilter(null)}
                  className="rounded p-0.5 text-[#71717a] hover:text-white"
                  title="Clear champion filter"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              </div>
            ) : (
              <button
                onClick={() => setPickerOpen(true)}
                className="inline-flex h-[34px] items-center gap-1.5 rounded-lg border border-white/[0.07] bg-[#141418] px-3 text-xs font-medium text-[#d4d4d8] transition-colors hover:border-white/[0.16] hover:text-white"
              >
                Filter by champion
              </button>
            )}

            <div className="relative w-60">
              <Search className="pointer-events-none absolute left-3 top-2.5 h-3.5 w-3.5 text-[#71717a]" />
              <input
                type="text"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="Search augment..."
                className="h-[34px] w-full rounded-lg border border-white/[0.07] bg-[#141418] pl-9 pr-3 text-xs text-[#f2f2f3] placeholder:text-[#71717a] outline-none focus:border-white/25"
              />
            </div>
          </div>
        </div>

        {/* Live In-Game Detected Cards (shown ONLY when 3 options are actively detected in-game) */}
        {liveCards.length > 0 && (
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
            {liveCards.map((rec) => {
              const info = catalog.augments.get(rec.augmentId);
              const isBest =
                Math.abs((rec.winRate ?? 0) - bestLiveWr) < 0.05 && rec.verdict !== "reroll";
              const verdictLabel = isBest
                ? "Best Pick"
                : rec.verdict === "reroll"
                ? "Reroll"
                : "Pickable";
              const verdictColor = isBest
                ? "text-[#4ade80]"
                : rec.verdict === "reroll"
                ? "text-[#e57373]"
                : "text-[#60a5fa]";
              const delta = rec.deltaPp ?? 0;
              return (
                <div
                  key={rec.augmentId}
                  className={`rounded-xl border bg-[#131317] p-4 ${
                    isBest ? "border-[#4ade80]/35" : "border-white/[0.08]"
                  }`}
                >
                  <div className="flex items-center justify-between">
                    <span className={`text-xs font-semibold ${verdictColor}`}>
                      {verdictLabel}
                    </span>
                    <span className="font-mono text-xs text-[#a1a1aa] tabular-nums">
                      {delta >= 0 ? "+" : ""}
                      {delta.toFixed(1)}pp · {fmtPct(rec.winRate)}
                    </span>
                  </div>
                  <div className="mt-2.5 flex items-center gap-3">
                    {info?.iconUrl && (
                      <img
                        src={info.iconUrl}
                        alt={info.name}
                        className="h-10 w-10 rounded-lg border border-white/[0.1] bg-[#1a1a20] object-contain p-0.5"
                      />
                    )}
                    <div className="min-w-0">
                      <div className="truncate text-sm font-medium text-white">
                        {info?.name ?? `Augment #${rec.augmentId}`}
                      </div>
                      <div className="text-[11px] capitalize text-[#71717a]">
                        {rec.rarity} · Tier {rec.tier}
                      </div>
                    </div>
                  </div>
                </div>
              );
            })}
          </div>
        )}

        {/* Clean Augment Tier Table */}
        <div className="flex-1 overflow-auto rounded-xl border border-white/[0.06] bg-[#131317]">
          <table className="w-full border-collapse text-left">
            <thead className="sticky top-0 z-10 border-b border-white/[0.06] bg-[#131317]/95 text-[11px] font-medium text-[#71717a] backdrop-blur">
              <tr>
                <th className="px-4 py-3">Augment</th>
                <th className="px-4 py-3">Rarity</th>
                <th className="px-4 py-3">Tier</th>
                <th className="px-4 py-3 text-right">Win Rate</th>
                <th className="px-4 py-3 text-right">Delta</th>
                <th className="px-4 py-3">Notes</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-white/[0.045] text-[13px]">
              {filtered.slice(0, 100).map((rec) => {
                const info = catalog.augments.get(rec.augmentId);
                const delta = rec.deltaPp ?? 0;
                return (
                  <tr
                    key={rec.augmentId}
                    className="transition-colors hover:bg-white/[0.03]"
                  >
                    <td className="px-4 py-3">
                      <div className="flex items-center gap-3">
                        {info?.iconUrl ? (
                          <img
                            src={info.iconUrl}
                            alt={info.name}
                            className="h-8 w-8 shrink-0 rounded-lg border border-white/[0.08] bg-[#1a1a20] object-contain p-0.5"
                            loading="lazy"
                          />
                        ) : (
                          <div className="h-8 w-8 shrink-0 rounded-lg bg-[#1a1a20]" />
                        )}
                        <span className="font-medium text-[#f2f2f3]">
                          {info?.name ?? `Augment #${rec.augmentId}`}
                        </span>
                      </div>
                    </td>
                    <td className="px-4 py-3">
                      <span
                        className={`inline-flex rounded-md border px-2 py-0.5 text-[11px] capitalize ${rarityBadgeClass(
                          rec.rarity
                        )}`}
                      >
                        {rec.rarity}
                      </span>
                    </td>
                    <td className="px-4 py-3">
                      <span
                        className={`inline-flex min-w-[30px] justify-center rounded-md border px-1.5 py-0.5 font-mono text-xs font-semibold ${tierBadgeClass(
                          rec.tier
                        )}`}
                      >
                        {rec.tier}
                      </span>
                    </td>
                    <td className="px-4 py-3 text-right font-mono text-xs text-[#e4e4e7] tabular-nums">
                      {fmtPct(rec.winRate)}
                    </td>
                    <td
                      className={`px-4 py-3 text-right font-mono text-xs font-medium tabular-nums ${
                        delta >= 0 ? "text-[#4ade80]" : "text-[#e57373]"
                      }`}
                    >
                      {delta >= 0 ? "+" : ""}
                      {delta.toFixed(1)}pp
                    </td>
                    <td className="max-w-md px-4 py-3 text-xs text-[#8e8e98]">
                      <span className="line-clamp-1">{rec.synergyNote ?? "—"}</span>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </div>

      <CommandPalette
        open={pickerOpen}
        catalog={catalog}
        title="Filter Augments by Champion"
        placeholder="Search champion..."
        allowClear={selectedChampionId != null}
        onClose={() => setPickerOpen(false)}
        onSelectChampion={(cid) => onSelectChampionFilter(cid)}
        onClearSelection={() => onSelectChampionFilter(null)}
      />
    </div>
  );
}
