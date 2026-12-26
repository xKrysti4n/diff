import { useMemo, useState } from "react";
import type { RuneId, RuneInfo, RunePageSetup } from "../bindings";
import type { CatalogIndex } from "../lib/catalog";

interface RuneMatrixProps {
  runes: RunePageSetup;
  catalog: CatalogIndex;
}

const STYLE_META: Record<number, { name: string; color: string; ring: string }> = {
  8000: { name: "Precision", color: "#e5c07b", ring: "ring-[#e5c07b]/80" },
  8100: { name: "Domination", color: "#e06c75", ring: "ring-[#e06c75]/80" },
  8200: { name: "Sorcery", color: "#8b9cf4", ring: "ring-[#8b9cf4]/80" },
  8300: { name: "Inspiration", color: "#56b6c2", ring: "ring-[#56b6c2]/80" },
  8400: { name: "Resolve", color: "#6cc070", ring: "ring-[#6cc070]/80" },
};

// Standard 3x3 League stat shard grid
const SHARD_GRID: Array<Array<{ id: RuneId; label: string; short: string }>> = [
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

function splitStyleRows(list: RuneInfo[]): {
  keystones: RuneInfo[];
  tiers: RuneInfo[][];
} {
  const keystones = list.filter((r) => r.isKeystone);
  const minors = list.filter((r) => !r.isKeystone);
  const tiers: RuneInfo[][] = [];
  if (minors.length > 0) {
    const perRow = Math.max(3, Math.ceil(minors.length / 3));
    for (let i = 0; i < minors.length; i += perRow) {
      tiers.push(minors.slice(i, i + perRow));
    }
  }
  return { keystones, tiers: tiers.slice(0, 3) };
}

/**
 * Authentic League of Legends spatial Rune Matrix (like dpm.lol & Blitz.gg):
 * renders all perks of the Primary & Secondary trees plus the 3x3 Stat Shards grid,
 * lighting up selected perks in full color while dimming inactive ones.
 */
export function RuneMatrix({ runes, catalog }: RuneMatrixProps) {
  const [hoveredText, setHoveredText] = useState<{ title: string; desc: string } | null>(null);

  const primarySelected = useMemo(
    () => new Set(runes.selectedPerkIds.slice(0, 4)),
    [runes.selectedPerkIds]
  );
  const secondarySelected = useMemo(
    () => new Set(runes.selectedPerkIds.slice(4, 6)),
    [runes.selectedPerkIds]
  );
  const shardSelected = runes.selectedPerkIds.slice(6, 9);

  // Infer style IDs from actual selected perks if primaryStyleId is missing or 0
  const inferredPrimaryStyle =
    runes.primaryStyleId ||
    catalog.runes.get(runes.selectedPerkIds[0])?.styleId ||
    8100;
  const inferredSubStyle =
    runes.subStyleId ||
    catalog.runes.get(runes.selectedPerkIds[4])?.styleId ||
    8200;

  const primaryMeta = STYLE_META[inferredPrimaryStyle] ?? {
    name: "Primary",
    color: "#e5c07b",
    ring: "ring-[#e5c07b]/80",
  };
  const subMeta = STYLE_META[inferredSubStyle] ?? {
    name: "Secondary",
    color: "#8b9cf4",
    ring: "ring-[#8b9cf4]/80",
  };

  const primaryTree = useMemo(
    () => splitStyleRows(catalog.runesByStyle.get(inferredPrimaryStyle) ?? []),
    [catalog.runesByStyle, inferredPrimaryStyle]
  );
  const subTree = useMemo(
    () => splitStyleRows(catalog.runesByStyle.get(inferredSubStyle) ?? []),
    [catalog.runesByStyle, inferredSubStyle]
  );

  // Fallback if catalog hasn't hydrated full trees yet
  const hasFullTrees = primaryTree.keystones.length > 0 && primaryTree.tiers.length > 0;

  return (
    <div className="flex flex-col justify-between gap-3">
      <div className="grid grid-cols-2 gap-6">
        {/* PRIMARY TREE */}
        <div className="flex flex-col items-center gap-3">
          <div className="flex items-center gap-2 text-xs font-semibold" style={{ color: primaryMeta.color }}>
            <span
              className="h-2 w-2 rounded-full"
              style={{ backgroundColor: primaryMeta.color }}
            />
            {primaryMeta.name}
          </div>

          {hasFullTrees ? (
            <>
              {/* Keystones Row */}
              <div className="flex items-center justify-center gap-2.5 pb-1">
                {primaryTree.keystones.map((r) => {
                  const active = primarySelected.has(r.id);
                  return (
                    <button
                      key={r.id}
                      type="button"
                      onMouseEnter={() =>
                        setHoveredText({ title: r.name, desc: r.shortDesc || "Keystone Rune" })
                      }
                      onMouseLeave={() => setHoveredText(null)}
                      className={`relative flex h-11 w-11 items-center justify-center rounded-full bg-[#0e0e11] transition-all duration-150 ${
                        active
                          ? `scale-105 ring-2 ${primaryMeta.ring} shadow-[0_0_16px_rgba(0,0,0,0.6)]`
                          : "opacity-25 grayscale hover:opacity-55"
                      }`}
                    >
                      <img
                        src={r.iconUrl}
                        alt={r.name}
                        className="h-9 w-9 object-contain"
                      />
                    </button>
                  );
                })}
              </div>

              <div className="h-px w-full bg-white/[0.06]" />

              {/* 3 Minor Rows */}
              <div className="flex w-full flex-col gap-2.5">
                {primaryTree.tiers.map((row, rIdx) => (
                  <div key={rIdx} className="flex items-center justify-center gap-3">
                    {row.map((r) => {
                      const active = primarySelected.has(r.id);
                      return (
                        <button
                          key={r.id}
                          type="button"
                          onMouseEnter={() =>
                            setHoveredText({ title: r.name, desc: r.shortDesc || primaryMeta.name })
                          }
                          onMouseLeave={() => setHoveredText(null)}
                          className={`relative flex h-8 w-8 items-center justify-center rounded-full bg-[#0e0e11] transition-all duration-150 ${
                            active
                              ? `ring-[1.5px] ${primaryMeta.ring}`
                              : "opacity-25 grayscale hover:opacity-55"
                          }`}
                        >
                          <img
                            src={r.iconUrl}
                            alt={r.name}
                            className="h-7 w-7 rounded-full object-contain"
                          />
                        </button>
                      );
                    })}
                  </div>
                ))}
              </div>
            </>
          ) : (
            <div className="flex flex-col gap-2">
              {runes.selectedPerkIds.slice(0, 4).map((rid) => {
                const r = catalog.runes.get(rid);
                return (
                  <div key={rid} className="flex items-center gap-2 text-xs text-[#d4d4d8]">
                    {r?.iconUrl && <img src={r.iconUrl} alt={r.name} className="h-7 w-7 rounded-full" />}
                    <span>{r?.name ?? `#${rid}`}</span>
                  </div>
                );
              })}
            </div>
          )}
        </div>

        {/* SECONDARY TREE + 3x3 SHARDS */}
        <div className="flex flex-col items-center justify-between gap-3 border-l border-white/[0.06] pl-5">
          <div className="flex w-full flex-col items-center gap-2.5">
            <div className="flex items-center gap-2 text-xs font-semibold" style={{ color: subMeta.color }}>
              <span
                className="h-2 w-2 rounded-full"
                style={{ backgroundColor: subMeta.color }}
              />
              {subMeta.name}
            </div>

            {subTree.tiers.length > 0 ? (
              <div className="flex w-full flex-col gap-2.5 pt-1">
                {subTree.tiers.map((row, rIdx) => (
                  <div key={rIdx} className="flex items-center justify-center gap-3">
                    {row.map((r) => {
                      const active = secondarySelected.has(r.id);
                      return (
                        <button
                          key={r.id}
                          type="button"
                          onMouseEnter={() =>
                            setHoveredText({ title: r.name, desc: r.shortDesc || subMeta.name })
                          }
                          onMouseLeave={() => setHoveredText(null)}
                          className={`relative flex h-8 w-8 items-center justify-center rounded-full bg-[#0e0e11] transition-all duration-150 ${
                            active
                              ? `ring-[1.5px] ${subMeta.ring}`
                              : "opacity-25 grayscale hover:opacity-55"
                          }`}
                        >
                          <img
                            src={r.iconUrl}
                            alt={r.name}
                            className="h-7 w-7 rounded-full object-contain"
                          />
                        </button>
                      );
                    })}
                  </div>
                ))}
              </div>
            ) : (
              <div className="flex flex-col gap-2">
                {runes.selectedPerkIds.slice(4, 6).map((rid) => {
                  const r = catalog.runes.get(rid);
                  return (
                    <div key={rid} className="flex items-center gap-2 text-xs text-[#d4d4d8]">
                      {r?.iconUrl && <img src={r.iconUrl} alt={r.name} className="h-7 w-7 rounded-full" />}
                      <span>{r?.name ?? `#${rid}`}</span>
                    </div>
                  );
                })}
              </div>
            )}
          </div>

          {/* 3x3 Stat Shards Matrix */}
          <div className="w-full border-t border-white/[0.06] pt-2.5">
            <div className="flex flex-col gap-1.5">
              {SHARD_GRID.map((row, rowIdx) => {
                const chosenInRow = shardSelected[rowIdx];
                return (
                  <div key={rowIdx} className="flex items-center justify-center gap-3">
                    {row.map((cell, colIdx) => {
                      const active = chosenInRow === cell.id;
                      const info = catalog.runes.get(cell.id);
                      return (
                        <button
                          key={`${rowIdx}-${colIdx}`}
                          type="button"
                          onMouseEnter={() =>
                            setHoveredText({
                              title: info?.name ?? cell.label,
                              desc: cell.label,
                            })
                          }
                          onMouseLeave={() => setHoveredText(null)}
                          className={`flex h-6 w-6 items-center justify-center rounded-full border bg-[#0e0e11] font-mono text-[8.5px] font-semibold transition-all ${
                            active
                              ? "border-[#e5c07b] text-[#f6d78a] shadow-sm"
                              : "border-white/[0.08] text-[#71717a] opacity-30 grayscale hover:opacity-65"
                          }`}
                        >
                          {info?.iconUrl ? (
                            <img src={info.iconUrl} alt={cell.label} className="h-4 w-4" />
                          ) : (
                            cell.short
                          )}
                        </button>
                      );
                    })}
                  </div>
                );
              })}
            </div>
          </div>
        </div>
      </div>

      {/* Crisp Fixed-Height Hover Caption (zero layout shift!) */}
      <div className="min-h-[20px] truncate border-t border-white/[0.05] pt-2 text-center text-[11px] text-[#8e8e98]">
        {hoveredText ? (
          <span>
            <strong className="font-medium text-[#f2f2f3]">{hoveredText.title}</strong>
            {hoveredText.desc && hoveredText.desc !== hoveredText.title
              ? ` — ${hoveredText.desc}`
              : ""}
          </span>
        ) : (
          <span className="text-[#52525b]">
            {primaryMeta.name} + {subMeta.name} · Hover any rune for details
          </span>
        )}
      </div>
    </div>
  );
}
