import type { MouseEvent } from "react";
import { Pencil, Plus } from "lucide-react";
import type { ChampionId, DraftSlot_Serialize, Role } from "../../bindings";
import type { GameTooltipData } from "../../components/GameTooltip";
import { RoleIcon } from "../../components/RoleIcon";
import type { CatalogIndex } from "../../lib/catalog";
import { champSplashUrl, fmtPct, roleLabel } from "../../lib/format";
import { ROLES } from "./draftHelpers";

interface DraftTeamRailProps {
  side: "allies" | "enemies";
  slots: DraftSlot_Serialize[];
  bans: ChampionId[];
  winPct: number | null;
  damageProfile?: { physicalPct: number | null; magicPct: number | null; truePct: number | null } | null;
  banPhase: boolean;
  isLive: boolean;
  activeRole: Role | null;
  localRole: Role;
  previewChampionByRole?: Partial<Record<Role, ChampionId>>;
  catalog: CatalogIndex;
  onFocusLane?: (role: Role) => void;
  onEditSlot: (side: "allies" | "enemies", idx: number, role: Role, hasChampion: boolean) => void;
  onEditBan: (side: "allies" | "enemies", banIdx: number, hasBan: boolean) => void;
  onShowTooltip: (e: MouseEvent, data: GameTooltipData) => void;
  onMoveTooltip: (e: MouseEvent) => void;
  onHideTooltip: () => void;
}

export function DraftTeamRail({
  side,
  slots,
  bans,
  winPct,
  damageProfile,
  banPhase,
  isLive,
  activeRole,
  localRole,
  previewChampionByRole,
  catalog,
  onFocusLane,
  onEditSlot,
  onEditBan,
  onShowTooltip,
  onMoveTooltip,
  onHideTooltip,
}: DraftTeamRailProps) {
  const isEnemy = side === "enemies";
  const lockedCount = slots.filter((s) => s.championId != null).length;

  return (
    <aside className={`df-rail ${isEnemy ? "is-right" : ""}`}>
      {/* Team header band */}
      <div className="df-team-head">
        <div>
          <h3>{isEnemy ? "Enemies" : "Your team"}</h3>
          <small>
            {banPhase
              ? "Ban phase"
              : `${lockedCount} / 5 locked`}
          </small>
          {!isEnemy && !banPhase && lockedCount > 0 && damageProfile && (
            <div
              className="df-team-dmg-bar"
              title={`Ally damage: ${fmtPct(damageProfile.physicalPct, 0)} AD · ${fmtPct(damageProfile.magicPct, 0)} AP · ${fmtPct(damageProfile.truePct, 0)} True`}
            >
              <div style={{ width: `${damageProfile.physicalPct ?? 50}%`, background: "#e6b968" }} />
              <div style={{ width: `${damageProfile.magicPct ?? 45}%`, background: "#60a5fa" }} />
              <div style={{ width: `${damageProfile.truePct ?? 5}%`, background: "#e4e4e7" }} />
            </div>
          )}
        </div>
        <strong className="df-team-pct">
          {banPhase || winPct == null ? "—" : fmtPct(winPct)}
        </strong>
      </div>

      {/* 5 Role Lanes */}
      {ROLES.map((r, idx) => {
        const slot = slots[idx];
        const lockedId = slot?.championId ?? null;
        const previewId = !isEnemy && !banPhase ? (previewChampionByRole?.[r] ?? null) : null;
        const shownId = lockedId ?? previewId;
        const champ = shownId != null ? catalog.champions.get(shownId) : null;
        const isMe = !isEnemy && (slot?.isLocalPlayer || r === localRole);
        const isActive = !isEnemy && activeRole === r;
        const isEmpty = champ == null;
        const isPreviewing = lockedId == null && previewId != null;

        let subLabel = "";
        if (!isEnemy) {
          if (isMe) {
            subLabel = banPhase
              ? "Intent"
              : lockedId != null
              ? "Locked in"
              : isPreviewing
              ? "Preview"
              : "Pick a champion";
          } else if (!banPhase) {
            if (isPreviewing) subLabel = "Ally preview";
            else if (lockedId == null) subLabel = "View suggestions →";
          }
        }

        const handleLaneClick = () => {
          if (!isEnemy && onFocusLane && !banPhase) {
            onFocusLane(r);
          } else if (!isLive) {
            onEditSlot(side, idx, r, lockedId != null);
          }
        };

        return (
          <div
            key={`${side}-${r}`}
            role="button"
            tabIndex={0}
            onClick={handleLaneClick}
            onKeyDown={(e) => {
              if (e.key === "Enter" || e.key === " ") {
                e.preventDefault();
                handleLaneClick();
              }
            }}
            className={`df-lane ${isActive ? "is-active" : ""} ${isEmpty ? "is-empty" : ""}`}
            title={
              isEnemy
                ? isLive
                  ? `${roleLabel(r)}${champ ? ` · ${champ.name}` : ""}`
                  : `Click to edit Enemy ${roleLabel(r)}`
                : `Focus ${roleLabel(r)} recommendations`
            }
          >
            {champ && (
              <img
                src={champSplashUrl(champ.key)}
                alt={champ.name}
                draggable={false}
                className="df-lane-splash"
              />
            )}

            <div className="df-lane-content">
              <div className="df-lane-meta">
                <RoleIcon role={r} className="h-3.5 w-3.5 shrink-0" />
                <span>
                  {roleLabel(r)}
                  {isMe ? " · You" : ""}
                </span>
              </div>
              <h2 className="df-lane-name">
                {champ
                  ? champ.name
                  : !isEnemy && !banPhase
                  ? "Suggest a pick"
                  : "Waiting…"}
              </h2>
              {subLabel && <span className="df-lane-sub">{subLabel}</span>}
            </div>

            {!isLive && (
              <button
                type="button"
                className="df-lane-edit"
                title={lockedId != null ? `Change or clear ${roleLabel(r)}` : `Pick ${roleLabel(r)}`}
                onClick={(e) => {
                  e.stopPropagation();
                  onEditSlot(side, idx, r, lockedId != null);
                }}
              >
                {lockedId != null ? (
                  <Pencil className="h-2.5 w-2.5" />
                ) : (
                  <Plus className="h-3 w-3" />
                )}
                <span>{lockedId != null ? "Edit" : "Set"}</span>
              </button>
            )}
          </div>
        );
      })}

      {/* 5 Bans Strip */}
      <div className="df-bans">
        <span className="df-bans-label">Bans</span>
        {[0, 1, 2, 3, 4].map((bIdx) => {
          const cid = bans[bIdx] ?? null;
          const champ = cid != null ? catalog.champions.get(cid) : null;
          return (
            <button
              key={`${side}-ban-${bIdx}`}
              type="button"
              disabled={isLive}
              onClick={() => !isLive && onEditBan(side, bIdx, cid != null)}
              onMouseEnter={(e) => {
                if (champ) {
                  onShowTooltip(e, {
                    title: champ.name,
                    subtitle: isEnemy ? "Enemy Ban" : "Ally Ban",
                    description: !isLive ? "Click to change or clear ban" : undefined,
                    iconUrl: champ.iconUrl,
                  });
                }
              }}
              onMouseMove={onMoveTooltip}
              onMouseLeave={onHideTooltip}
              className={`df-ban-slot ${champ ? "is-filled" : ""}`}
              title={
                champ
                  ? `${champ.name}${!isLive ? " · Click to edit ban" : ""}`
                  : !isLive
                  ? "Add ban"
                  : "Empty ban slot"
              }
            >
              {champ?.iconUrl ? (
                <img src={champ.iconUrl} alt={champ.name} draggable={false} />
              ) : (
                !isLive && <Plus className="h-3 w-3 opacity-55" />
              )}
            </button>
          );
        })}
      </div>
    </aside>
  );
}
