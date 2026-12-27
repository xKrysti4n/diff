import { ChevronRight, Gamepad2 } from "lucide-react";
import type { ChampionId, GameMode, StateSnapshot_Serialize } from "../../bindings";
import type { CatalogIndex } from "../../lib/catalog";
import { fmtPct, modeLabel } from "../../lib/format";

interface DraftBannerProps {
  snapshot: StateSnapshot_Serialize;
  catalog: CatalogIndex;
  onJumpToChampion: (id: ChampionId, mode: GameMode) => void;
  onJumpToDraft?: () => void;
  onJumpToAugments?: () => void;
}

export function DraftBanner({
  snapshot,
  catalog,
  onJumpToChampion,
  onJumpToDraft,
  onJumpToAugments,
}: DraftBannerProps) {
  if (snapshot.phase === "disconnected" || snapshot.phase === "lobby") {
    return null;
  }

  if (snapshot.draft) {
    const d = snapshot.draft;
    const localChamp = d.localChampion ? catalog.champions.get(d.localChampion) : null;
    const winProb = d.winProbability ?? 50;

    return (
      <div className="ds-live">
        <button
          type="button"
          onClick={onJumpToDraft}
          className="inline-flex items-center gap-2.5 font-semibold text-[var(--ink)] hover:underline"
        >
          {localChamp?.iconUrl ? (
            <img
              src={localChamp.iconUrl}
              alt={localChamp.name}
              className="h-5 w-5 rounded border border-white/20 object-cover"
            />
          ) : (
            <Gamepad2 className="h-4 w-4" />
          )}
          <span>Champ Select</span>
        </button>

        <span className="text-[11.5px] text-[#a1a1aa]">
          {localChamp ? `${localChamp.name} · ` : ""}
          {modeLabel(d.mode)}
        </span>

        {d.winProbability != null && (
          <span className="font-mono text-[11.5px] text-[#a1a1aa] tabular-nums">
            Win Prob{" "}
            <strong className={winProb >= 50 ? "text-[#4ade80]" : "text-[#f87171]"}>
              {fmtPct(d.winProbability)}
            </strong>
          </span>
        )}

        {d.allyDamage && (
          <span className="hidden font-mono text-[11px] text-[#85858f] sm:inline tabular-nums">
            AD {fmtPct(d.allyDamage.physicalPct, 0)} / AP {fmtPct(d.allyDamage.magicPct, 0)}
          </span>
        )}

        {d.benchChampions.length > 0 && (
          <div className="hidden items-center gap-1.5 md:flex">
            <span className="text-[11px] text-[#85858f]">Bench</span>
            {d.benchChampions.slice(0, 7).map((cid) => {
              const bc = catalog.champions.get(cid);
              return (
                <button
                  key={cid}
                  type="button"
                  onClick={() => onJumpToChampion(cid, d.mode)}
                  title={bc?.name ?? `#${cid}`}
                  className="overflow-hidden rounded border border-white/15 hover:border-[var(--ink)]"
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

        <div className="ml-auto flex items-center gap-3">
          {d.localChampion != null && (
            <button
              type="button"
              onClick={() => onJumpToChampion(d.localChampion!, d.mode)}
              className="inline-flex items-center gap-1 font-semibold text-[#f4f4f6] hover:text-white"
            >
              <span>{localChamp?.name ?? `#${d.localChampion}`} Build</span>
              <ChevronRight className="h-3.5 w-3.5" />
            </button>
          )}
          <button
            type="button"
            onClick={onJumpToDraft}
            className="inline-flex items-center gap-1 font-semibold text-[var(--ink)] hover:underline"
          >
            <span>Draft</span>
            <ChevronRight className="h-3.5 w-3.5" />
          </button>
        </div>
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
      <div className="ds-live">
        <span className="inline-flex items-center gap-2.5 font-semibold text-[var(--ink)]">
          {champ?.iconUrl ? (
            <img
              src={champ.iconUrl}
              alt={champ.name}
              className="h-5 w-5 rounded border border-white/20 object-cover"
            />
          ) : (
            <Gamepad2 className="h-4 w-4" />
          )}
          <span>In Game</span>
        </span>

        <span className="text-[11.5px] text-[#a1a1aa]">
          {champ ? `${champ.name} · ` : ""}
          {modeLabel(lg.mode)}
        </span>

        <span className="font-mono text-[11.5px] text-[#a1a1aa] tabular-nums">
          {mins}:{secs} · Lv {lg.level}
        </span>

        <div className="ml-auto flex items-center gap-3">
          <button
            type="button"
            onClick={() => onJumpToChampion(lg.championId, lg.mode)}
            className="inline-flex items-center gap-1 font-semibold text-[#f4f4f6] hover:text-white"
          >
            <span>Build</span>
            <ChevronRight className="h-3.5 w-3.5" />
          </button>
          {(lg.mode === "aramMayhem" || lg.mode === "arena") && onJumpToAugments && (
            <button
              type="button"
              onClick={onJumpToAugments}
              className="inline-flex items-center gap-1 font-semibold text-[var(--ink)] hover:underline"
            >
              <span>Augments</span>
              <ChevronRight className="h-3.5 w-3.5" />
            </button>
          )}
        </div>
      </div>
    );
  }

  return null;
}
