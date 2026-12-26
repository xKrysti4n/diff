import { useEffect, useState } from "react";
import { ArrowUpRight, Plus, RotateCcw } from "lucide-react";
import {
  commands,
  type ChampionId,
  type DraftSlot_Serialize,
  type DraftState_Serialize,
  type GameMode,
  type Role,
} from "../../bindings";
import { CommandPalette } from "../../components/CommandPalette";
import { RoleIcon } from "../../components/RoleIcon";
import type { CatalogIndex } from "../../lib/catalog";
import { fmtPct, roleLabel, roleShort } from "../../lib/format";

interface DraftViewProps {
  catalog: CatalogIndex;
  liveDraft: DraftState_Serialize | null;
  onSelectChampion: (id: ChampionId, role: Role | null, mode: GameMode) => void;
}

const ROLES: Role[] = ["top", "jungle", "mid", "adc", "support"];

function emptyDraft(): DraftState_Serialize {
  return {
    mode: "rankedSolo",
    allies: ROLES.map((r, i) => ({
      cellId: i,
      championId: null,
      assignedRole: r,
      isLocalPlayer: r === "mid",
      completed: false,
    })),
    enemies: ROLES.map((r, i) => ({
      cellId: i + 5,
      championId: null,
      assignedRole: r,
      isLocalPlayer: false,
      completed: false,
    })),
    allyBans: [],
    enemyBans: [],
    benchChampions: [],
    localChampion: null,
    winProbability: 50,
    allyDamage: { physicalPct: 50, magicPct: 45, truePct: 5 },
    recommendations: [],
  };
}

export function DraftView({ catalog, liveDraft, onSelectChampion }: DraftViewProps) {
  const [draft, setDraft] = useState<DraftState_Serialize>(() => liveDraft ?? emptyDraft());
  const [analyzed, setAnalyzed] = useState<DraftState_Serialize | null>(null);
  const [targetRole, setTargetRole] = useState<Role>("mid");

  const [pickerTarget, setPickerTarget] = useState<{
    side: "allies" | "enemies";
    idx: number;
    label: string;
    hasChampion: boolean;
  } | null>(null);

  useEffect(() => {
    if (liveDraft) {
      setDraft(liveDraft);
      const localRole = liveDraft.allies.find((s) => s.isLocalPlayer)?.assignedRole;
      if (localRole) setTargetRole(localRole);
    }
  }, [liveDraft]);

  useEffect(() => {
    let active = true;
    commands.analyzeDraft(draft, targetRole).then((res) => {
      if (active) setAnalyzed(res);
    });
    return () => {
      active = false;
    };
  }, [draft, targetRole]);

  const updateSlot = (side: "allies" | "enemies", idx: number, championId: ChampionId | null) => {
    setDraft((prev) => {
      const nextSide: DraftSlot_Serialize[] = prev[side].map((slot, i) =>
        i === idx ? { ...slot, championId, completed: championId != null } : slot
      );
      return { ...prev, [side]: nextSide };
    });
  };

  /** Clicking a recommended champion in the center assigns it to YOUR draft slot. */
  const pickRecommendedChampion = (championId: ChampionId) => {
    setDraft((prev) => {
      let targetIdx = prev.allies.findIndex((s) => s.assignedRole === targetRole);
      if (targetIdx < 0) targetIdx = prev.allies.findIndex((s) => s.isLocalPlayer);
      if (targetIdx < 0) targetIdx = 0;
      const nextAllies = prev.allies.map((slot, i) =>
        i === targetIdx
          ? { ...slot, championId, completed: true, isLocalPlayer: true }
          : { ...slot, isLocalPlayer: false }
      );
      return { ...prev, allies: nextAllies, localChampion: championId };
    });
  };

  const view = analyzed ?? draft;
  const winProb = view.winProbability ?? 50;
  const redProb = Math.max(0, 100 - winProb);
  const dmg = view.allyDamage ?? { physicalPct: 50, magicPct: 45, truePct: 5 };
  const recs = view.recommendations;

  return (
    <div className="h-full overflow-y-auto">
      <div className="mx-auto flex min-h-full max-w-[1220px] flex-col gap-5 px-6 py-6">
        {/* Header Row */}
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div className="flex items-baseline gap-3">
            <h1 className="text-xl font-semibold tracking-tight text-white">Draft</h1>
            <span className="text-xs text-[#71717a]">
              {liveDraft ? "Synced with League Client" : "Click a slot or recommendation to assign"}
            </span>
          </div>

          <div className="flex flex-wrap items-center gap-2.5">
            <div className="inline-flex items-center rounded-lg border border-white/[0.06] bg-[#141418] p-1">
              {ROLES.map((r) => (
                <button
                  key={r}
                  onClick={() => {
                    setTargetRole(r);
                    setDraft((prev) => ({
                      ...prev,
                      allies: prev.allies.map((s) => ({
                        ...s,
                        isLocalPlayer: s.assignedRole === r,
                      })),
                    }));
                  }}
                  className={`inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium transition-all ${
                    targetRole === r
                      ? "bg-[#23232a] text-white"
                      : "text-[#71717a] hover:text-[#d4d4d8]"
                  }`}
                >
                  <RoleIcon role={r} className="h-3 w-3" />
                  {roleShort(r)}
                </button>
              ))}
            </div>

            <button
              onClick={() => setDraft(emptyDraft())}
              className="inline-flex h-[34px] items-center gap-1.5 rounded-lg border border-white/[0.07] bg-[#141418] px-3 text-xs font-medium text-[#a1a1aa] transition-colors hover:border-white/[0.15] hover:text-white"
            >
              <RotateCcw className="h-3.5 w-3.5" />
              Reset
            </button>
          </div>
        </div>

        {/* Bans Strip (shown when bans are present) */}
        {(draft.allyBans.length > 0 || draft.enemyBans.length > 0) && (
          <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-white/[0.06] bg-[#131317] px-4 py-2.5">
            <div className="flex items-center gap-2.5">
              <span className="text-[11px] font-medium text-[#60a5fa]">Blue Bans</span>
              <div className="flex items-center gap-1.5">
                {draft.allyBans.slice(0, 5).map((cid, idx) => {
                  const c = catalog.champions.get(cid);
                  return (
                    <div
                      key={`${cid}-${idx}`}
                      title={c?.name ?? `#${cid}`}
                      className="h-7 w-7 overflow-hidden rounded-md border border-white/[0.1] opacity-70 grayscale"
                    >
                      {c?.iconUrl && <img src={c.iconUrl} alt={c.name} className="h-full w-full object-cover" />}
                    </div>
                  );
                })}
              </div>
            </div>
            <div className="flex items-center gap-2.5">
              <div className="flex items-center gap-1.5">
                {draft.enemyBans.slice(0, 5).map((cid, idx) => {
                  const c = catalog.champions.get(cid);
                  return (
                    <div
                      key={`${cid}-${idx}`}
                      title={c?.name ?? `#${cid}`}
                      className="h-7 w-7 overflow-hidden rounded-md border border-white/[0.1] opacity-70 grayscale"
                    >
                      {c?.iconUrl && <img src={c.iconUrl} alt={c.name} className="h-full w-full object-cover" />}
                    </div>
                  );
                })}
              </div>
              <span className="text-[11px] font-medium text-[#e57373]">Red Bans</span>
            </div>
          </div>
        )}

        {/* 3-Column 5v5 Board */}
        <div className="grid flex-1 grid-cols-1 gap-5 lg:grid-cols-[260px_1fr_260px]">
          <TeamColumn
            title="Blue Team"
            accent="text-[#60a5fa]"
            slots={draft.allies}
            catalog={catalog}
            onPickSlot={(idx, slot) =>
              setPickerTarget({
                side: "allies",
                idx,
                label: `Blue · ${slot.assignedRole ? roleLabel(slot.assignedRole) : `Slot ${idx + 1}`}`,
                hasChampion: slot.championId != null,
              })
            }
          />

          {/* Center: Win Prob + Damage + Click-to-Pick Recommendations */}
          <div className="flex flex-col gap-4">
            <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
              <div className="rounded-2xl border border-white/[0.06] bg-[#131317] p-4">
                <div className="flex items-baseline justify-between">
                  <span className="text-xs font-medium text-[#a1a1aa]">Win Probability</span>
                  <span
                    className={`font-mono text-lg font-semibold tabular-nums ${
                      winProb >= 50 ? "text-[#4ade80]" : "text-[#e57373]"
                    }`}
                  >
                    {fmtPct(winProb)}
                  </span>
                </div>
                <div className="mt-3 flex h-2 w-full overflow-hidden rounded-full bg-[#e57373]/40">
                  <div
                    className="bg-[#60a5fa] transition-all duration-300"
                    style={{ width: `${Math.min(100, Math.max(0, winProb))}%` }}
                  />
                </div>
                <div className="mt-2 flex justify-between font-mono text-[11px] text-[#71717a] tabular-nums">
                  <span>Blue {fmtPct(winProb)}</span>
                  <span>Red {fmtPct(redProb)}</span>
                </div>
              </div>

              <div className="rounded-2xl border border-white/[0.06] bg-[#131317] p-4">
                <div className="flex items-baseline justify-between">
                  <span className="text-xs font-medium text-[#a1a1aa]">Ally Damage</span>
                  <span className="font-mono text-xs text-[#d4d4d8] tabular-nums">
                    {fmtPct(dmg.physicalPct, 0)} AD · {fmtPct(dmg.magicPct, 0)} AP
                  </span>
                </div>
                <div className="mt-3 flex h-2 w-full overflow-hidden rounded-full bg-white/[0.06]">
                  <div
                    className="bg-[#e6b968] transition-all duration-300"
                    style={{ width: `${dmg.physicalPct ?? 50}%` }}
                  />
                  <div
                    className="bg-[#60a5fa] transition-all duration-300"
                    style={{ width: `${dmg.magicPct ?? 45}%` }}
                  />
                  <div
                    className="bg-[#e4e4e7] transition-all duration-300"
                    style={{ width: `${dmg.truePct ?? 5}%` }}
                  />
                </div>
                <div className="mt-2 flex items-center gap-3 font-mono text-[11px] text-[#71717a]">
                  <span className="text-[#e6b968]">Physical</span>
                  <span className="text-[#60a5fa]">Magic</span>
                  <span className="text-[#d4d4d8]">True</span>
                </div>
              </div>
            </div>

            {/* Recommended Picks: Clicking picks into your slot; explicit button opens Build */}
            <div className="flex flex-1 flex-col rounded-2xl border border-white/[0.06] bg-[#131317] p-4">
              <div className="mb-3 flex items-center justify-between">
                <h2 className="text-xs font-semibold text-[#e4e4e7]">
                  Suggested {roleLabel(targetRole)} Picks
                </h2>
                <span className="text-[11px] text-[#71717a]">Click row to pick</span>
              </div>

              <div className="divide-y divide-white/[0.045]">
                {recs.length === 0 ? (
                  <div className="py-10 text-center text-xs text-[#71717a]">
                    Pick ally or enemy champions to see tailored suggestions.
                  </div>
                ) : (
                  recs.map((rec, idx) => {
                    const c = catalog.champions.get(rec.championId);
                    const isPicked = draft.allies.some(
                      (s) => s.assignedRole === targetRole && s.championId === rec.championId
                    );
                    return (
                      <div
                        key={rec.championId}
                        onClick={() => pickRecommendedChampion(rec.championId)}
                        className={`group flex cursor-pointer items-center justify-between gap-3 rounded-lg px-2.5 py-2.5 transition-colors ${
                          isPicked ? "bg-white/[0.07]" : "hover:bg-white/[0.035]"
                        }`}
                      >
                        <div className="flex min-w-0 items-center gap-3">
                          <span className="w-5 font-mono text-xs text-[#71717a] tabular-nums">
                            {idx + 1}
                          </span>
                          {c?.iconUrl && (
                            <img
                              src={c.iconUrl}
                              alt={c.name}
                              className="h-9 w-9 shrink-0 rounded-lg border border-white/[0.1] object-cover"
                            />
                          )}
                          <div className="min-w-0">
                            <div className="flex items-center gap-2">
                              <span className="text-[13px] font-medium text-[#f2f2f3]">
                                {c?.name ?? `#${rec.championId}`}
                              </span>
                              {isPicked && (
                                <span className="text-[10.5px] font-medium text-[#4ade80]">
                                  Picked
                                </span>
                              )}
                            </div>
                            <div className="mt-0.5 truncate text-[11.5px] text-[#8e8e98]">
                              {rec.reasons.join(" · ")}
                            </div>
                          </div>
                        </div>

                        <div className="flex shrink-0 items-center gap-3">
                          <div className="text-right font-mono tabular-nums">
                            <div className="text-xs font-medium text-[#4ade80]">
                              {fmtPct(rec.predictedWinRate)}
                            </div>
                            <div className="text-[10px] text-[#71717a]">
                              {(rec.score ?? 0).toFixed(1)}
                            </div>
                          </div>
                          <button
                            onClick={(e) => {
                              e.stopPropagation();
                              onSelectChampion(rec.championId, targetRole, draft.mode);
                            }}
                            title={`Open ${c?.name ?? "champion"} build`}
                            className="inline-flex items-center gap-0.5 rounded-md border border-white/[0.08] bg-[#1a1a20] px-2 py-1 text-[11px] text-[#a1a1aa] opacity-0 transition-all hover:border-white/20 hover:text-white group-hover:opacity-100"
                          >
                            Build
                            <ArrowUpRight className="h-3 w-3" />
                          </button>
                        </div>
                      </div>
                    );
                  })
                )}
              </div>
            </div>
          </div>

          <TeamColumn
            title="Red Team"
            accent="text-[#e57373]"
            slots={draft.enemies}
            catalog={catalog}
            onPickSlot={(idx, slot) =>
              setPickerTarget({
                side: "enemies",
                idx,
                label: `Red · ${slot.assignedRole ? roleLabel(slot.assignedRole) : `Slot ${idx + 1}`}`,
                hasChampion: slot.championId != null,
              })
            }
          />
        </div>
      </div>

      <CommandPalette
        open={pickerTarget != null}
        catalog={catalog}
        title={pickerTarget?.label}
        placeholder="Search champion..."
        allowClear={pickerTarget?.hasChampion ?? false}
        onClose={() => setPickerTarget(null)}
        onSelectChampion={(cid) => {
          if (pickerTarget) updateSlot(pickerTarget.side, pickerTarget.idx, cid);
        }}
        onClearSelection={() => {
          if (pickerTarget) updateSlot(pickerTarget.side, pickerTarget.idx, null);
        }}
      />
    </div>
  );
}

function TeamColumn({
  title,
  accent,
  slots,
  catalog,
  onPickSlot,
}: {
  title: string;
  accent: string;
  slots: DraftSlot_Serialize[];
  catalog: CatalogIndex;
  onPickSlot: (idx: number, slot: DraftSlot_Serialize) => void;
}) {
  return (
    <div className="flex flex-col gap-2">
      <div className={`px-1 text-xs font-semibold ${accent}`}>{title}</div>
      <div className="space-y-2">
        {slots.map((slot, idx) => {
          const champ = slot.championId ? catalog.champions.get(slot.championId) : null;
          return (
            <button
              key={slot.cellId}
              onClick={() => onPickSlot(idx, slot)}
              className={`group flex w-full items-center gap-3 rounded-xl border p-2.5 text-left transition-all duration-150 ${
                slot.isLocalPlayer
                  ? "border-white/25 bg-[#19191f]"
                  : "border-white/[0.06] bg-[#131317] hover:border-white/[0.14] hover:bg-[#18181e]"
              }`}
            >
              <div
                className={`flex h-10 w-10 shrink-0 items-center justify-center overflow-hidden rounded-lg border ${
                  champ
                    ? "border-white/[0.12] bg-[#1c1c22]"
                    : "border-dashed border-white/[0.14] bg-[#101014] text-[#52525b] group-hover:text-[#a1a1aa]"
                }`}
              >
                {champ?.iconUrl ? (
                  <img src={champ.iconUrl} alt={champ.name} className="h-full w-full object-cover" />
                ) : (
                  <Plus className="h-4 w-4" />
                )}
              </div>

              <div className="min-w-0 flex-1">
                <div className="flex items-center justify-between">
                  <span className="inline-flex items-center gap-1 text-[11px] text-[#71717a]">
                    {slot.assignedRole && <RoleIcon role={slot.assignedRole} className="h-3 w-3" />}
                    {slot.assignedRole ? roleLabel(slot.assignedRole) : `Slot ${idx + 1}`}
                  </span>
                  {slot.isLocalPlayer && (
                    <span className="text-[10px] font-medium text-[#e4e4e7]">You</span>
                  )}
                </div>
                <div
                  className={`mt-0.5 truncate text-[13px] font-medium ${
                    champ ? "text-[#f2f2f3]" : "text-[#52525b] group-hover:text-[#a1a1aa]"
                  }`}
                >
                  {champ ? champ.name : "Select champion"}
                </div>
              </div>
            </button>
          );
        })}
      </div>
    </div>
  );
}
