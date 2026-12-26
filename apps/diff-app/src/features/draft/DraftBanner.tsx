import { ArrowRight } from "lucide-react";
import type { ChampionId, GameMode, StateSnapshot_Serialize } from "../../bindings";
import type { CatalogIndex } from "../../lib/catalog";
import { fmtPct, modeLabel } from "../../lib/format";

interface DraftBannerProps {
  snapshot: StateSnapshot_Serialize;
  catalog: CatalogIndex;
  onJumpToChampion: (id: ChampionId, mode: GameMode) => void;
  onJumpToDraft?: () => void;
}

export function DraftBanner({
  snapshot,
  catalog,
  onJumpToChampion,
  onJumpToDraft,
}: DraftBannerProps) {
  if (snapshot.phase === "disconnected" || snapshot.phase === "lobby") {
    return null;
  }

  if (snapshot.draft) {
    const d = snapshot.draft;
    const localChamp = d.localChampion ? catalog.champions.get(d.localChampion) : null;
    const winProb = d.winProbability ?? 50;

    return (
      <div className="flex shrink-0 flex-wrap items-center justify-between gap-3 border-b border-white/[0.07] bg-[#151519] px-6 py-2 text-xs">
        <div className="flex flex-wrap items-center gap-4">
          <button
            onClick={onJumpToDraft}
            className="inline-flex items-center gap-2 font-medium text-[#f2f2f3] hover:underline"
          >
            <span className="h-2 w-2 rounded-full bg-[#4ade80]" />
            Champ Select · {modeLabel(d.mode)}
          </button>

          {d.winProbability != null && (
            <span className="font-mono text-[11.5px] text-[#a1a1aa] tabular-nums">
              Win Prob{" "}
              <strong className={winProb >= 50 ? "text-[#4ade80]" : "text-[#e57373]"}>
                {fmtPct(d.winProbability)}
              </strong>
            </span>
          )}

          {d.allyDamage && (
            <span className="hidden font-mono text-[11px] text-[#71717a] sm:inline tabular-nums">
              AD {fmtPct(d.allyDamage.physicalPct, 0)} / AP {fmtPct(d.allyDamage.magicPct, 0)}
            </span>
          )}

          {d.benchChampions.length > 0 && (
            <div className="hidden items-center gap-1.5 md:flex">
              <span className="text-[11px] text-[#71717a]">Bench</span>
              {d.benchChampions.slice(0, 7).map((cid) => {
                const bc = catalog.champions.get(cid);
                return (
                  <button
                    key={cid}
                    onClick={() => onJumpToChampion(cid, d.mode)}
                    title={bc?.name ?? `#${cid}`}
                    className="overflow-hidden rounded border border-white/[0.1] hover:border-white/40"
                  >
                    {bc?.iconUrl ? (
                      <img src={bc.iconUrl} alt={bc.name} className="h-5 w-5 object-cover" />
                    ) : (
                      <span className="px-1 font-mono text-[10px]">{cid}</span>
                    )}
                  </button>
                );
              })}
            </div>
          )}
        </div>

        {d.localChampion != null && (
          <button
            onClick={() => onJumpToChampion(d.localChampion!, d.mode)}
            className="inline-flex items-center gap-1.5 rounded-md bg-[#f2f2f3] px-2.5 py-1 text-[11.5px] font-medium text-[#0e0e10] hover:bg-white"
          >
            {localChamp?.iconUrl && (
              <img
                src={localChamp.iconUrl}
                alt={localChamp.name}
                className="h-4 w-4 rounded-sm object-cover"
              />
            )}
            {localChamp?.name ?? `#${d.localChampion}`} Build
            <ArrowRight className="h-3 w-3" />
          </button>
        )}
      </div>
    );
  }

  if (snapshot.liveGame) {
    const lg = snapshot.liveGame;
    const champ = catalog.champions.get(lg.championId);
    const mins = Math.floor((lg.gameTimeSecs ?? 0) / 60);
    const secs = Math.floor((lg.gameTimeSecs ?? 0) % 60)
      .toString()
      .padStart(2, "0");

    return (
      <div className="flex shrink-0 flex-wrap items-center justify-between gap-3 border-b border-white/[0.07] bg-[#151519] px-6 py-2 text-xs">
        <div className="flex items-center gap-4">
          <span className="inline-flex items-center gap-2 font-medium text-[#f2f2f3]">
            <span className="h-2 w-2 rounded-full bg-[#60a5fa]" />
            In Game · {modeLabel(lg.mode)}
          </span>
          <span className="font-mono text-[11.5px] text-[#a1a1aa] tabular-nums">
            {mins}:{secs} · Lv {lg.level}
          </span>
        </div>
        <button
          onClick={() => onJumpToChampion(lg.championId, lg.mode)}
          className="inline-flex items-center gap-1.5 rounded-md border border-white/[0.12] bg-[#1d1d22] px-2.5 py-1 text-[11.5px] font-medium text-[#f2f2f3] hover:bg-[#26262c]"
        >
          {champ?.iconUrl && (
            <img src={champ.iconUrl} alt={champ.name} className="h-4 w-4 rounded-sm" />
          )}
          {champ?.name ?? `#${lg.championId}`} Build
          <ArrowRight className="h-3 w-3" />
        </button>
      </div>
    );
  }

  return null;
}
