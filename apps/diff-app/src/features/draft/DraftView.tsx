import { useEffect, useState } from "react";
import { ChevronRight, Plus, RotateCcw } from "lucide-react";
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
import { ViewMasthead } from "../../components/ViewMasthead";
import type { CatalogIndex } from "../../lib/catalog";
import { fmtPct, roleLabel } from "../../lib/format";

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

  const selectLane = (r: Role) => {
    setTargetRole(r);
    setDraft((prev) => ({
      ...prev,
      allies: prev.allies.map((s) => ({
        ...s,
        isLocalPlayer: s.assignedRole === r,
      })),
    }));
  };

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
    <div className="flex h-full flex-col overflow-y-auto">
      <ViewMasthead title="Draft" patch={catalog.patch}>
        <button
          type="button"
          className="ds-mini"
          onClick={() => setDraft(emptyDraft())}
        >
          <RotateCcw className="h-3.5 w-3.5" />
          Reset
        </button>
        <span className="text-xs font-medium text-[#a1a1aa]">
          {liveDraft ? "Synced with League Client" : "Practice draft · Click a lane or slot"}
        </span>
      </ViewMasthead>

      <div className="ds-sheet">
        {/* Blue vs Red Win Odds Bar */}
        <div className="mb-4 flex items-center gap-3 font-mono text-xs font-semibold tabular-nums">
          <span className="font-sans text-[13px] font-bold text-[#93c5fd]">Blue team</span>
          <span className="text-[#93c5fd]">{fmtPct(winProb)}</span>
          <div className="h-1.5 flex-1 overflow-hidden rounded-full bg-[#fb7185]/80">
            <div
              className="h-full border-r-2 border-[#09090b] bg-[#60a5fa] transition-all duration-200"
              style={{ width: `${Math.min(100, Math.max(0, winProb))}%` }}
            />
          </div>
          <span className="text-[#fda4af]">{fmtPct(redProb)}</span>
          <span className="font-sans text-[13px] font-bold text-[#fda4af]">Red team</span>
        </div>

        {/* Ally Damage Profile + Bans Strip */}
        <div className="mb-5 flex flex-wrap items-center justify-between gap-4 rounded-xl border border-white/[0.08] bg-[#0e0f14] px-4 py-2.5 text-xs">
          <div className="flex items-center gap-3">
            <span className="text-[11px] font-semibold uppercase tracking-wider text-[#85858f]">
              Ally Damage
            </span>
            <div className="flex h-1.5 w-36 overflow-hidden rounded-full bg-white/[0.07]">
              <div
                className="bg-[#e6b968] transition-all duration-200"
                style={{ width: `${dmg.physicalPct ?? 50}%` }}
              />
              <div
                className="bg-[#60a5fa] transition-all duration-200"
                style={{ width: `${dmg.magicPct ?? 45}%` }}
              />
              <div
                className="bg-[#e4e4e7] transition-all duration-200"
                style={{ width: `${dmg.truePct ?? 5}%` }}
              />
            </div>
            <span className="font-mono text-[11px] text-[#a1a1aa] tabular-nums">
              <span className="text-[#e6b968]">{fmtPct(dmg.physicalPct, 0)} AD</span>
              {" · "}
              <span className="text-[#60a5fa]">{fmtPct(dmg.magicPct, 0)} AP</span>
            </span>
          </div>

          {(draft.allyBans.length > 0 || draft.enemyBans.length > 0) && (
            <div className="flex items-center gap-4">
              {draft.allyBans.length > 0 && (
                <div className="flex items-center gap-1.5">
                  <span className="text-[10.5px] font-semibold text-[#93c5fd]">Bans</span>
                  {draft.allyBans.slice(0, 5).map((cid, idx) => {
                    const c = catalog.champions.get(cid);
                    return (
                      <div
                        key={`ab-${cid}-${idx}`}
                        title={c?.name ?? `#${cid}`}
                        className="h-6 w-6 overflow-hidden rounded border border-white/10 opacity-70 grayscale"
                      >
                        {c?.iconUrl && (
                          <img src={c.iconUrl} alt={c.name} className="h-full w-full object-cover" />
                        )}
                      </div>
                    );
                  })}
                </div>
              )}
              {draft.enemyBans.length > 0 && (
                <div className="flex items-center gap-1.5">
                  {draft.enemyBans.slice(0, 5).map((cid, idx) => {
                    const c = catalog.champions.get(cid);
                    return (
                      <div
                        key={`eb-${cid}-${idx}`}
                        title={c?.name ?? `#${cid}`}
                        className="h-6 w-6 overflow-hidden rounded border border-white/10 opacity-70 grayscale"
                      >
                        {c?.iconUrl && (
                          <img src={c.iconUrl} alt={c.name} className="h-full w-full object-cover" />
                        )}
                      </div>
                    );
                  })}
                  <span className="text-[10.5px] font-semibold text-[#fda4af]">Bans</span>
                </div>
              )}
            </div>
          )}
        </div>

        {/* Paired 5-Lane Draft Rows */}
        <div className="space-y-1.5">
          {ROLES.map((r, idx) => {
            const allySlot = draft.allies[idx];
            const enemySlot = draft.enemies[idx];
            const allyChamp = allySlot?.championId
              ? catalog.champions.get(allySlot.championId)
              : null;
            const enemyChamp = enemySlot?.championId
              ? catalog.champions.get(enemySlot.championId)
              : null;
            const isMyLane = targetRole === r;

            return (
              <div
                key={r}
                className="grid grid-cols-[minmax(0,1fr)_clamp(96px,14vw,150px)_minmax(0,1fr)] items-stretch gap-2"
              >
                {/* Blue Slot */}
                <button
                  type="button"
                  title={`Edit Blue · ${roleLabel(r)}`}
                  onClick={() =>
                    setPickerTarget({
                      side: "allies",
                      idx,
                      label: `Blue · ${roleLabel(r)}`,
                      hasChampion: allySlot?.championId != null,
                    })
                  }
                  className={`flex items-center gap-3 rounded-[9px] border px-3 py-2 text-left transition-colors ${
                    isMyLane
                      ? "border-[var(--tint)] bg-[var(--glow)] text-[var(--ink)]"
                      : "border-white/[0.085] bg-[#0e0f14] text-[#f4f4f6] hover:border-white/20 hover:bg-[#14151c]"
                  }`}
                >
                  {allyChamp?.iconUrl ? (
                    <img
                      src={allyChamp.iconUrl}
                      alt={allyChamp.name}
                      className="h-9 w-9 shrink-0 rounded-lg border border-white/15 object-cover"
                    />
                  ) : (
                    <span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border border-dashed border-white/15 text-[#85858f]">
                      <Plus className="h-4 w-4" />
                    </span>
                  )}
                  <strong className="truncate text-[13px] font-semibold">
                    {allyChamp ? allyChamp.name : "Add pick"}
                  </strong>
                  {isMyLane && (
                    <span className="ml-auto rounded bg-white/[0.08] px-1.5 py-0.5 text-[10.5px] font-semibold text-[var(--ink)]">
                      You
                    </span>
                  )}
                </button>

                {/* Center Lane Selector */}
                <button
                  type="button"
                  aria-pressed={isMyLane}
                  title={`Play ${roleLabel(r)}`}
                  onClick={() => selectLane(r)}
                  className={`flex items-center justify-center gap-2 rounded-lg text-xs font-semibold transition-colors ${
                    isMyLane
                      ? "text-[var(--ink)]"
                      : "text-[#a1a1aa] hover:bg-white/[0.04] hover:text-white"
                  }`}
                >
                  <RoleIcon role={r} className="h-4 w-4" />
                  <span>{roleLabel(r)}</span>
                </button>

                {/* Red Slot */}
                <button
                  type="button"
                  title={`Edit Red · ${roleLabel(r)}`}
                  onClick={() =>
                    setPickerTarget({
                      side: "enemies",
                      idx,
                      label: `Red · ${roleLabel(r)}`,
                      hasChampion: enemySlot?.championId != null,
                    })
                  }
                  className="flex flex-row-reverse items-center gap-3 rounded-[9px] border border-white/[0.085] bg-[#0e0f14] px-3 py-2 text-right text-[#f4f4f6] transition-colors hover:border-white/20 hover:bg-[#14151c]"
                >
                  {enemyChamp?.iconUrl ? (
                    <img
                      src={enemyChamp.iconUrl}
                      alt={enemyChamp.name}
                      className="h-9 w-9 shrink-0 rounded-lg border border-white/15 object-cover"
                    />
                  ) : (
                    <span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border border-dashed border-white/15 text-[#85858f]">
                      <Plus className="h-4 w-4" />
                    </span>
                  )}
                  <strong className="truncate text-[13px] font-semibold">
                    {enemyChamp ? enemyChamp.name : "Add pick"}
                  </strong>
                </button>
              </div>
            );
          })}
        </div>

        {/* Suggested Picks */}
        <h2 className="ds-section-h2">
          Suggested picks <small>{roleLabel(targetRole)}</small>
        </h2>

        {recs.length === 0 ? (
          <div className="rounded-xl border border-white/[0.07] bg-[#0e0f14] py-10 text-center text-xs text-[#85858f]">
            Pick ally or enemy champions to see tailored suggestions.
          </div>
        ) : (
          <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-4">
            {recs.slice(0, 8).map((rec) => {
              const c = catalog.champions.get(rec.championId);
              const isPicked = draft.allies.some(
                (s) => s.assignedRole === targetRole && s.championId === rec.championId
              );
              return (
                <div
                  key={rec.championId}
                  className={`flex items-center justify-between rounded-lg border transition-colors ${
                    isPicked
                      ? "border-[var(--tint)] bg-[var(--glow)]"
                      : "border-white/[0.08] bg-[#0e0f14] hover:border-white/20"
                  }`}
                >
                  <button
                    type="button"
                    title={`Pick ${c?.name ?? "champion"}`}
                    onClick={() => pickRecommendedChampion(rec.championId)}
                    className="flex min-w-0 flex-1 items-center gap-2.5 p-2 text-left"
                  >
                    {c?.iconUrl && (
                      <img
                        src={c.iconUrl}
                        alt={c.name}
                        className="h-8 w-8 shrink-0 rounded-md border border-white/15 object-cover"
                      />
                    )}
                    <div className="min-w-0">
                      <div className="flex items-center gap-1.5">
                        <strong className="truncate text-xs font-semibold text-[#f4f4f6]">
                          {c?.name ?? `#${rec.championId}`}
                        </strong>
                        <span className="font-mono text-[11px] font-semibold text-[#73b5ff] tabular-nums">
                          {fmtPct(rec.predictedWinRate)}
                        </span>
                      </div>
                      {rec.reasons[0] && (
                        <div className="truncate text-[10.5px] text-[#85858f]">
                          {rec.reasons[0]}
                        </div>
                      )}
                    </div>
                  </button>
                  <button
                    type="button"
                    title={`Open ${c?.name ?? "champion"} build`}
                    onClick={() => onSelectChampion(rec.championId, targetRole, draft.mode)}
                    className="flex h-full items-center px-2 text-[#85858f] hover:text-white"
                  >
                    <ChevronRight className="h-4 w-4" />
                  </button>
                </div>
              );
            })}
          </div>
        )}
      </div>

      <CommandPalette
        open={pickerTarget != null}
        catalog={catalog}
        title={pickerTarget?.label}
        placeholder="Choose a champion..."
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
