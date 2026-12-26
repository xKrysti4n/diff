import { useMemo, type MouseEvent } from "react";
import type { RuneId, RuneInfo, RunePageSetup } from "../bindings";
import type { CatalogIndex } from "../lib/catalog";
import type { GameTooltipData } from "./GameTooltip";

interface RuneMatrixProps {
  runes: RunePageSetup;
  catalog: CatalogIndex;
  onShowTooltip?: (e: MouseEvent, data: GameTooltipData) => void;
  onMoveTooltip?: (e: MouseEvent) => void;
  onHideTooltip?: () => void;
}

const CDRAGON_STYLES =
  "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1/perk-images/styles";

const STYLE_ORDER = [8000, 8100, 8200, 8400, 8300] as const;

const STYLE_META: Record<
  number,
  { name: string; color: string; glow: string; icon: string }
> = {
  8000: {
    name: "Precision",
    color: "#e6b968",
    glow: "rgba(230, 185, 104, 0.5)",
    icon: `${CDRAGON_STYLES}/7201_precision.png`,
  },
  8100: {
    name: "Domination",
    color: "#f87171",
    glow: "rgba(248, 113, 113, 0.5)",
    icon: `${CDRAGON_STYLES}/7200_domination.png`,
  },
  8200: {
    name: "Sorcery",
    color: "#818cf8",
    glow: "rgba(129, 140, 248, 0.55)",
    icon: `${CDRAGON_STYLES}/7202_sorcery.png`,
  },
  8300: {
    name: "Inspiration",
    color: "#38bdf8",
    glow: "rgba(56, 189, 248, 0.5)",
    icon: `${CDRAGON_STYLES}/7203_whimsy.png`,
  },
  8400: {
    name: "Resolve",
    color: "#4ade80",
    glow: "rgba(74, 222, 128, 0.5)",
    icon: `${CDRAGON_STYLES}/7204_resolve.png`,
  },
};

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

export function RuneMatrix({
  runes,
  catalog,
  onShowTooltip,
  onMoveTooltip,
  onHideTooltip,
}: RuneMatrixProps) {
  const primarySelected = useMemo(
    () => new Set(runes.selectedPerkIds.slice(0, 4)),
    [runes.selectedPerkIds]
  );
  const secondarySelected = useMemo(
    () => new Set(runes.selectedPerkIds.slice(4, 6)),
    [runes.selectedPerkIds]
  );
  const shardSelected = runes.selectedPerkIds.slice(6, 9);

  const inferredPrimaryStyle =
    runes.primaryStyleId ||
    catalog.runes.get(runes.selectedPerkIds[0])?.styleId ||
    8000;
  const inferredSubStyle =
    runes.subStyleId ||
    catalog.runes.get(runes.selectedPerkIds[4])?.styleId ||
    8200;

  const primaryMeta = STYLE_META[inferredPrimaryStyle] ?? STYLE_META[8000];
  const subMeta = STYLE_META[inferredSubStyle] ?? STYLE_META[8200];

  const primaryTree = useMemo(
    () => splitStyleRows(catalog.runesByStyle.get(inferredPrimaryStyle) ?? []),
    [catalog.runesByStyle, inferredPrimaryStyle]
  );
  const subTree = useMemo(
    () => splitStyleRows(catalog.runesByStyle.get(inferredSubStyle) ?? []),
    [catalog.runesByStyle, inferredSubStyle]
  );

  const hasFullTrees = primaryTree.keystones.length > 0 && primaryTree.tiers.length > 0;

  return (
    <div className="inline-grid grid-cols-1 gap-7 sm:grid-cols-2">
      {/* PRIMARY TREE */}
      <div className="flex flex-col items-center gap-3">
        <div className="flex items-center gap-2.5">
          {STYLE_ORDER.map((sid) => {
            const m = STYLE_META[sid];
            const active = sid === inferredPrimaryStyle;
            return (
              <img
                key={sid}
                src={m.icon}
                alt={m.name}
                title={m.name}
                className={`h-4 w-4 object-contain transition-all ${
                  active ? "scale-110 opacity-100" : "opacity-25 grayscale"
                }`}
                style={
                  active ? { filter: `drop-shadow(0 0 8px ${m.glow})` } : undefined
                }
              />
            );
          })}
        </div>

        {hasFullTrees ? (
          <>
            {/* Radiant Keystones */}
            <div className="flex items-center justify-center gap-2.5 py-0.5">
              {primaryTree.keystones.map((r) => {
                const active = primarySelected.has(r.id);
                return (
                  <button
                    key={r.id}
                    type="button"
                    onMouseEnter={(e) =>
                      onShowTooltip?.(e, {
                        title: r.name,
                        subtitle: `${primaryMeta.name} Keystone`,
                        description: r.shortDesc || undefined,
                        iconUrl: r.iconUrl,
                      })
                    }
                    onMouseMove={(e) => onMoveTooltip?.(e)}
                    onMouseLeave={() => onHideTooltip?.()}
                    className={`tactile-press relative flex items-center justify-center transition-all duration-150 hover:scale-110 ${
                      active
                        ? "h-12 w-12 scale-105 opacity-100"
                        : "h-9 w-9 opacity-24 grayscale hover:opacity-65"
                    }`}
                  >
                    <img
                      src={r.iconUrl}
                      alt={r.name}
                      className="h-full w-full object-contain"
                      style={
                        active
                          ? { filter: `drop-shadow(0 0 16px ${primaryMeta.glow})` }
                          : undefined
                      }
                    />
                  </button>
                );
              })}
            </div>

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
                        onMouseEnter={(e) =>
                          onShowTooltip?.(e, {
                            title: r.name,
                            subtitle: `${primaryMeta.name} Rune`,
                            description: r.shortDesc || undefined,
                            iconUrl: r.iconUrl,
                          })
                        }
                        onMouseMove={(e) => onMoveTooltip?.(e)}
                        onMouseLeave={() => onHideTooltip?.()}
                        className={`tactile-press relative flex h-8 w-8 items-center justify-center rounded-full bg-[#09090b]/85 transition-all duration-150 hover:scale-110 ${
                          active
                            ? "scale-105 opacity-100"
                            : "border border-white/[0.08] opacity-24 grayscale hover:opacity-65"
                        }`}
                        style={
                          active
                            ? {
                                border: `1.5px solid ${primaryMeta.color}`,
                                boxShadow: `0 0 14px ${primaryMeta.glow}`,
                              }
                            : undefined
                        }
                      >
                        <img
                          src={r.iconUrl}
                          alt={r.name}
                          className="h-6 w-6 rounded-full object-contain"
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
                  {r?.iconUrl && (
                    <img src={r.iconUrl} alt={r.name} className="h-7 w-7 rounded-full" />
                  )}
                  <span>{r?.name ?? `#${rid}`}</span>
                </div>
              );
            })}
          </div>
        )}
      </div>

      {/* SECONDARY TREE + 3x3 SHARDS */}
      <div className="flex flex-col items-center justify-between gap-3">
        <div className="flex w-full flex-col items-center gap-2.5">
          <div className="flex items-center gap-2.5">
            {STYLE_ORDER.filter((sid) => sid !== inferredPrimaryStyle).map((sid) => {
              const m = STYLE_META[sid];
              const active = sid === inferredSubStyle;
              return (
                <img
                  key={sid}
                  src={m.icon}
                  alt={m.name}
                  title={m.name}
                  className={`h-4 w-4 object-contain transition-all ${
                    active ? "scale-110 opacity-100" : "opacity-25 grayscale"
                  }`}
                  style={
                    active ? { filter: `drop-shadow(0 0 8px ${m.glow})` } : undefined
                  }
                />
              );
            })}
          </div>

          {subTree.tiers.length > 0 ? (
            <div className="flex w-full flex-col gap-2.5 pt-0.5">
              {subTree.tiers.map((row, rIdx) => (
                <div key={rIdx} className="flex items-center justify-center gap-3">
                  {row.map((r) => {
                    const active = secondarySelected.has(r.id);
                    return (
                      <button
                        key={r.id}
                        type="button"
                        onMouseEnter={(e) =>
                          onShowTooltip?.(e, {
                            title: r.name,
                            subtitle: `${subMeta.name} Rune`,
                            description: r.shortDesc || undefined,
                            iconUrl: r.iconUrl,
                          })
                        }
                        onMouseMove={(e) => onMoveTooltip?.(e)}
                        onMouseLeave={() => onHideTooltip?.()}
                        className={`tactile-press relative flex h-8 w-8 items-center justify-center rounded-full bg-[#09090b]/85 transition-all duration-150 hover:scale-110 ${
                          active
                            ? "scale-105 opacity-100"
                            : "border border-white/[0.08] opacity-24 grayscale hover:opacity-65"
                        }`}
                        style={
                          active
                            ? {
                                border: `1.5px solid ${subMeta.color}`,
                                boxShadow: `0 0 12px ${subMeta.glow}`,
                              }
                            : undefined
                        }
                      >
                        <img
                          src={r.iconUrl}
                          alt={r.name}
                          className="h-6 w-6 rounded-full object-contain"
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
                    {r?.iconUrl && (
                      <img src={r.iconUrl} alt={r.name} className="h-6 w-6 rounded-full" />
                    )}
                    <span>{r?.name ?? `#${rid}`}</span>
                  </div>
                );
              })}
            </div>
          )}
        </div>

        {/* 3x3 Stat Shards Matrix */}
        <div className="flex flex-col gap-1.5 pt-1">
          {SHARD_GRID.map((row, rowIdx) => {
            const chosenInRow = shardSelected[rowIdx];
            return (
              <div key={rowIdx} className="flex items-center justify-center gap-2.5">
                {row.map((cell, colIdx) => {
                  const active = chosenInRow === cell.id;
                  const info = catalog.runes.get(cell.id);
                  return (
                    <button
                      key={`${rowIdx}-${colIdx}`}
                      type="button"
                      onMouseEnter={(e) =>
                        onShowTooltip?.(e, {
                          title: info?.name ?? cell.label,
                          subtitle: "Stat Shard",
                          description: cell.label,
                          iconUrl: info?.iconUrl,
                        })
                      }
                      onMouseMove={(e) => onMoveTooltip?.(e)}
                      onMouseLeave={() => onHideTooltip?.()}
                      className={`flex h-6 w-6 items-center justify-center rounded-full border bg-[#08090e] font-mono text-[8.5px] font-bold transition-all ${
                        active
                          ? "border-[#e6b968] text-[#f6d78a] shadow-[0_0_10px_rgba(230,185,104,0.35)]"
                          : "border-white/[0.1] text-[#6b7186] opacity-30 grayscale hover:opacity-65"
                      }`}
                    >
                      {info?.iconUrl ? (
                        <img src={info.iconUrl} alt={cell.label} className="h-3.5 w-3.5" />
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
  );
}
