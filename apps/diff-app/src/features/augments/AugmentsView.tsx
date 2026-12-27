import { useEffect, useMemo, useState } from "react";
import { ChevronDown, Plus, Search, Sparkles, X } from "lucide-react";
import {
  commands,
  type AugmentId,
  type AugmentRarity,
  type AugmentRecommendation_Serialize,
  type ChampionId,
} from "../../bindings";
import { CommandPalette } from "../../components/CommandPalette";
import { ViewMasthead } from "../../components/ViewMasthead";
import type { CatalogIndex } from "../../lib/catalog";
import { fmtPct } from "../../lib/format";

interface AugmentsViewProps {
  catalog: CatalogIndex;
  selectedChampionId: ChampionId | null;
  detectedOptions: AugmentId[];
  onSelectChampionFilter: (id: ChampionId | null) => void;
}

const RARITIES: Array<{ id: AugmentRarity | "all"; label: string }> = [
  { id: "all", label: "All" },
  { id: "prismatic", label: "Prismatic" },
  { id: "gold", label: "Gold" },
  { id: "silver", label: "Silver" },
];

const RARITY_COLOR: Record<string, string> = {
  prismatic: "#c4b5fd",
  gold: "#e6b968",
  silver: "#d4d4d8",
};

function wrColor(wr?: number | null): string {
  const v = wr ?? 50;
  if (v >= 51.5) return "#73b5ff";
  if (v < 49.5) return "#f87171";
  return "#e4e4e7";
}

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

  const detectedSet = useMemo(() => new Set(detectedOptions), [detectedOptions]);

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
    <div className="flex h-full flex-col overflow-y-auto">
      <ViewMasthead title="Augments" patch={catalog.patch}>
        <button
          type="button"
          className="ds-mini"
          onClick={() => setPickerOpen(true)}
        >
          {selectedChamp ? (
            <img
              src={selectedChamp.iconUrl}
              alt={selectedChamp.name}
              className="h-5 w-5 rounded object-cover"
            />
          ) : (
            <Plus className="h-3.5 w-3.5" />
          )}
          <span>{selectedChamp ? selectedChamp.name : "Filter by champion"}</span>
          <ChevronDown className="h-3.5 w-3.5 text-[#a1a1aa]" />
        </button>

        {selectedChamp && (
          <button
            type="button"
            className="ds-mini !px-2.5"
            title="Clear champion filter"
            onClick={() => onSelectChampionFilter(null)}
          >
            <X className="h-3.5 w-3.5" />
          </button>
        )}
      </ViewMasthead>

      <div className="ds-sheet">
        {/* Toolbar: Rarity Segmented Control + Search */}
        <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
          <div className="ds-sets">
            {RARITIES.map((r) => (
              <button
                key={r.id}
                type="button"
                aria-pressed={rarity === r.id}
                onClick={() => setRarity(r.id)}
              >
                {r.label}
              </button>
            ))}
          </div>

          <label className="ds-filter-field w-full sm:w-64">
            <Search className="h-3.5 w-3.5 shrink-0" />
            <input
              type="text"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Search augments..."
            />
            {search && (
              <button
                type="button"
                title="Clear search"
                onClick={() => setSearch("")}
                className="text-[#85858f] hover:text-white"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            )}
          </label>
        </div>

        {/* Detected In-Game Roll */}
        {liveCards.length > 0 && (
          <div className="mb-6">
            <h2 className="ds-section-h2 !mt-0">
              Detected roll <small>ARAM Mayhem</small>
            </h2>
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
                  ? "text-[#f87171]"
                  : "text-[#73b5ff]";
                const delta = rec.deltaPp ?? 0;
                const rColor = RARITY_COLOR[rec.rarity] ?? "#d4d4d8";

                return (
                  <div
                    key={rec.augmentId}
                    className={`rounded-xl border p-4 ${
                      isBest
                        ? "border-[#4ade80]/35 bg-[#4ade80]/[0.06]"
                        : "border-white/[0.09] bg-[#0e0f14]"
                    }`}
                  >
                    <div className="flex items-center justify-between text-xs">
                      <span className={`font-semibold ${verdictColor}`}>{verdictLabel}</span>
                      <span className="font-mono text-[11.5px] text-[#a1a1aa] tabular-nums">
                        {delta >= 0 ? "+" : ""}
                        {delta.toFixed(1)}pp · {fmtPct(rec.winRate)}
                      </span>
                    </div>
                    <div className="mt-3 flex items-center gap-3">
                      <div
                        className="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg border"
                        style={{
                          borderColor: `color-mix(in srgb, ${rColor} 32%, transparent)`,
                          background: `color-mix(in srgb, ${rColor} 9%, transparent)`,
                        }}
                      >
                        {info?.iconUrl ? (
                          <img
                            src={info.iconUrl}
                            alt={info.name}
                            className="h-8 w-8 object-contain"
                          />
                        ) : (
                          <Sparkles className="h-4 w-4" style={{ color: rColor }} />
                        )}
                      </div>
                      <div className="min-w-0">
                        <div className="truncate text-[13px] font-semibold text-[#f4f4f6]">
                          {info?.name ?? `Augment #${rec.augmentId}`}
                        </div>
                        <div
                          className="text-[11px] font-medium capitalize"
                          style={{ color: rColor }}
                        >
                          {rec.rarity} · Tier {rec.tier}
                        </div>
                      </div>
                    </div>
                  </div>
                );
              })}
            </div>
          </div>
        )}

        {/* Augment List */}
        {filtered.length === 0 ? (
          <div className="flex flex-col items-center gap-3 py-14 text-xs text-[#a1a1aa]">
            <span>No matching augments</span>
            <button
              type="button"
              className="ds-mini"
              onClick={() => {
                setSearch("");
                setRarity("all");
              }}
            >
              Clear filters
            </button>
          </div>
        ) : (
          <div className="divide-y divide-white/[0.055]">
            {filtered.slice(0, 120).map((rec) => {
              const info = catalog.augments.get(rec.augmentId);
              const delta = rec.deltaPp ?? 0;
              const rColor = RARITY_COLOR[rec.rarity] ?? "#d4d4d8";
              const isDetected = detectedSet.has(rec.augmentId);

              return (
                <div
                  key={rec.augmentId}
                  className={`flex items-center gap-3.5 px-2.5 py-3.5 transition-colors hover:bg-white/[0.025] ${
                    isDetected ? "rounded-lg bg-[var(--glow)]" : ""
                  }`}
                >
                  <div
                    className="flex h-10 w-10 shrink-0 items-center justify-center rounded-[10px] border"
                    style={{
                      borderColor: `color-mix(in srgb, ${rColor} 28%, transparent)`,
                      background: `color-mix(in srgb, ${rColor} 8%, transparent)`,
                      color: rColor,
                    }}
                  >
                    {info?.iconUrl ? (
                      <img
                        src={info.iconUrl}
                        alt={info.name}
                        className="h-8 w-8 object-contain"
                        loading="lazy"
                      />
                    ) : (
                      <Sparkles className="h-4 w-4" />
                    )}
                  </div>

                  <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-baseline gap-2">
                      <strong className="text-[13.5px] font-semibold text-[#f4f4f6]">
                        {info?.name ?? `Augment #${rec.augmentId}`}
                      </strong>
                      <span
                        className="text-[11px] font-semibold capitalize"
                        style={{ color: rColor }}
                      >
                        {rec.rarity}
                      </span>
                      <span className="rounded border border-white/[0.09] bg-white/[0.04] px-1.5 py-0.5 font-mono text-[10px] font-semibold text-[#d4d4d8]">
                        {rec.tier}
                      </span>
                    </div>
                    <p className="mt-1 line-clamp-2 text-xs leading-relaxed text-[#a1a1aa]">
                      {rec.synergyNote || info?.description || "—"}
                    </p>
                  </div>

                  <div className="shrink-0 text-right font-mono tabular-nums">
                    <div
                      className="text-[13px] font-semibold"
                      style={{ color: wrColor(rec.winRate) }}
                    >
                      {fmtPct(rec.winRate)}
                    </div>
                    <div
                      className={`text-[11px] font-medium ${
                        delta >= 0 ? "text-[#4ade80]" : "text-[#f87171]"
                      }`}
                    >
                      {delta >= 0 ? "+" : ""}
                      {delta.toFixed(1)}pp
                    </div>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>

      <CommandPalette
        open={pickerOpen}
        catalog={catalog}
        title="Filter Augments by Champion"
        placeholder="Filter by champion..."
        allowClear={selectedChampionId != null}
        onClose={() => setPickerOpen(false)}
        onSelectChampion={(cid) => onSelectChampionFilter(cid)}
        onClearSelection={() => onSelectChampionFilter(null)}
      />
    </div>
  );
}
