import { useEffect, useMemo, useState } from "react";
import {
  ArrowLeft,
  ArrowRight,
  Check,
  ChevronRight,
  Download,
  Search,
  Wand2,
} from "lucide-react";
import {
  commands,
  type ChampionBuild_Serialize,
  type ChampionId,
  type GameMode,
  type Role,
  type SkillKey,
} from "../../bindings";
import { CommandPalette } from "../../components/CommandPalette";
import { RoleIcon } from "../../components/RoleIcon";
import { RuneMatrix } from "../../components/RuneMatrix";
import { TierShield } from "../../components/TierShield";
import type { CatalogIndex } from "../../lib/catalog";
import {
  champLoadingUrl,
  champSplashUrl,
  fmtDelta,
  fmtInt,
  fmtPct,
  modeLabel,
  rarityBadgeClass,
  roleLabel,
} from "../../lib/format";

interface ChampionViewProps {
  catalog: CatalogIndex;
  championId: ChampionId;
  mode: GameMode;
  role: Role | null;
  onModeChange: (mode: GameMode) => void;
  onSelectChampion: (id: ChampionId, role: Role | null) => void;
  onBack: () => void;
  onToast: (msg: string) => void;
}

const SKILL_ROWS: SkillKey[] = ["Q", "W", "E", "R"];

const SKILL_COLORS: Record<SkillKey, { cell: string; badge: string; label: string }> = {
  Q: {
    cell: "bg-[#60a5fa]/18 text-[#93c5fd] border-[#60a5fa]/35",
    badge: "bg-[#60a5fa]/15 text-[#93c5fd] border-[#60a5fa]/35",
    label: "text-[#93c5fd]",
  },
  W: {
    cell: "bg-[#4ade80]/16 text-[#86efac] border-[#4ade80]/30",
    badge: "bg-[#4ade80]/15 text-[#86efac] border-[#4ade80]/30",
    label: "text-[#86efac]",
  },
  E: {
    cell: "bg-[#f59e0b]/16 text-[#fcd34d] border-[#f59e0b]/30",
    badge: "bg-[#f59e0b]/15 text-[#fcd34d] border-[#f59e0b]/30",
    label: "text-[#fcd34d]",
  },
  R: {
    cell: "bg-[#c084fc]/20 text-[#e9d5ff] border-[#c084fc]/35",
    badge: "bg-[#c084fc]/18 text-[#e9d5ff] border-[#c084fc]/35",
    label: "text-[#e9d5ff]",
  },
};

function computeMaxOrder(order: SkillKey[]): SkillKey[] {
  const counts: Record<"Q" | "W" | "E", number> = { Q: 0, W: 0, E: 0 };
  const finishedAt: Record<"Q" | "W" | "E", number> = { Q: 99, W: 99, E: 99 };
  order.forEach((k, idx) => {
    if (k === "Q" || k === "W" || k === "E") {
      counts[k] += 1;
      if (counts[k] === 5 && finishedAt[k] === 99) {
        finishedAt[k] = idx;
      }
    }
  });
  return (["Q", "W", "E"] as Array<"Q" | "W" | "E">).sort((a, b) => {
    if (finishedAt[a] !== finishedAt[b]) return finishedAt[a] - finishedAt[b];
    return counts[b] - counts[a];
  });
}

export function ChampionView({
  catalog,
  championId,
  mode,
  role,
  onModeChange,
  onSelectChampion,
  onBack,
  onToast,
}: ChampionViewProps) {
  const [build, setBuild] = useState<ChampionBuild_Serialize | null>(null);
  const [importing, setImporting] = useState(false);
  const [imported, setImported] = useState(false);
  const [importingSpells, setImportingSpells] = useState(false);
  const [spellsImported, setSpellsImported] = useState(false);
  const [switcherOpen, setSwitcherOpen] = useState(false);
  const [hoveredItemId, setHoveredItemId] = useState<number | null>(null);

  const champ = catalog.champions.get(championId);

  useEffect(() => {
    let active = true;
    setImported(false);
    setSpellsImported(false);
    commands.getChampionBuild(championId, mode, role).then((res) => {
      if (active) setBuild(res);
    });
    return () => {
      active = false;
    };
  }, [championId, mode, role]);

  const maxOrder = useMemo(
    () => (build ? computeMaxOrder(build.skillOrder) : (["Q", "W", "E"] as SkillKey[])),
    [build]
  );

  const { counters, favorable } = useMemo(() => {
    if (!build) return { counters: [], favorable: [] };
    const neg = build.matchups
      .filter((m) => (m.delta ?? 0) < 0)
      .sort((a, b) => (a.delta ?? 0) - (b.delta ?? 0));
    const pos = build.matchups
      .filter((m) => (m.delta ?? 0) >= 0)
      .sort((a, b) => (b.delta ?? 0) - (a.delta ?? 0));
    return { counters: neg, favorable: pos };
  }, [build]);

  const handleImportRunes = async () => {
    setImporting(true);
    try {
      const message = await commands.importChampionRunes(championId, mode, role);
      setImported(true);
      onToast(message);
    } catch (err) {
      onToast(`Import failed: ${String(err)}`);
    } finally {
      setImporting(false);
    }
  };

  const handleImportSpells = async () => {
    setImportingSpells(true);
    try {
      const message = await commands.importChampionSpells(championId, mode, role);
      setSpellsImported(true);
      onToast(message);
    } catch (err) {
      onToast(`Spell import failed: ${String(err)}`);
    } finally {
      setImportingSpells(false);
    }
  };

  if (!build) {
    return (
      <div className="flex h-full items-center justify-center text-xs text-[#71717a]">
        Loading build...
      </div>
    );
  }

  const splashUrl = champ?.key ? champSplashUrl(champ.key) : null;
  const hoveredItem = hoveredItemId != null ? catalog.items.get(hoveredItemId) : null;
  const wr = build.winRate ?? 50;

  return (
    <div className="h-full overflow-y-auto">
      {/* Full-bleed Atmospheric Champion Header */}
      <div className="relative overflow-hidden border-b border-white/[0.06] bg-[#111114]">
        {splashUrl && (
          <img
            src={splashUrl}
            alt=""
            aria-hidden="true"
            className="pointer-events-none absolute inset-0 h-full w-full object-cover object-[center_20%] opacity-[0.26] transition-opacity duration-500"
          />
        )}
        <div
          aria-hidden="true"
          className="pointer-events-none absolute inset-0 bg-gradient-to-r from-[#0e0e10] via-[#0e0e10]/85 to-[#0e0e10]/30"
        />
        <div
          aria-hidden="true"
          className="pointer-events-none absolute inset-0 bg-gradient-to-t from-[#0e0e10] via-transparent to-transparent"
        />

        <div className="relative z-10 mx-auto max-w-[1180px] px-6 pb-5 pt-4">
          {/* Breadcrumb + Mode Switcher */}
          <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-3">
              <button
                onClick={onBack}
                className="inline-flex items-center gap-1.5 text-xs text-[#a1a1aa] transition-colors hover:text-white"
              >
                <ArrowLeft className="h-3.5 w-3.5" />
                Tier List
              </button>
              <span className="text-[#3f3f46]">/</span>
              <button
                onClick={() => setSwitcherOpen(true)}
                className="inline-flex items-center gap-1.5 rounded-md border border-white/[0.08] bg-[#16161a]/90 px-2.5 py-1 text-xs text-[#d4d4d8] transition-colors hover:border-white/[0.18] hover:text-white"
              >
                <Search className="h-3 w-3 text-[#71717a]" />
                Switch champion
              </button>
            </div>

            <div className="inline-flex rounded-lg border border-white/[0.07] bg-[#141418]/90 p-1">
              {(["rankedSolo", "aram", "aramMayhem"] as GameMode[]).map((m) => (
                <button
                  key={m}
                  onClick={() => onModeChange(m)}
                  className={`rounded-md px-3 py-1 text-xs font-medium transition-all duration-150 ${
                    mode === m
                      ? "bg-[#25252d] text-white"
                      : "text-[#8e8e98] hover:text-[#e4e4e7]"
                  }`}
                >
                  {modeLabel(m)}
                </button>
              ))}
            </div>
          </div>

          {/* Identity + Actions */}
          <div className="flex flex-wrap items-center justify-between gap-5">
            <div className="flex items-center gap-4">
              {champ?.iconUrl ? (
                <img
                  src={champ.iconUrl}
                  alt={champ.name}
                  className="h-16 w-16 rounded-2xl border border-white/[0.15] object-cover shadow-2xl"
                />
              ) : (
                <div className="h-16 w-16 rounded-2xl bg-[#1a1a20]" />
              )}

              <div>
                <div className="flex items-center gap-2.5">
                  <h1 className="text-[26px] font-semibold leading-none tracking-tight text-white">
                    {champ?.name ?? `Champion #${championId}`}
                  </h1>
                  {build.role && (
                    <span className="inline-flex items-center gap-1 rounded-md border border-white/[0.09] bg-[#16161b]/90 px-2 py-0.5 text-[11px] font-medium text-[#d4d4d8]">
                      <RoleIcon role={build.role} className="h-3 w-3 text-[#a1a1aa]" />
                      {roleLabel(build.role)}
                    </span>
                  )}
                </div>
                {champ?.title && (
                  <p className="mt-1 text-xs text-[#8e8e98]">{champ.title}</p>
                )}
              </div>
            </div>

            {/* Clean KPI Ribbon (like dpm.lol & Blitz) */}
            <div className="flex flex-wrap items-center gap-7 rounded-xl border border-white/[0.07] bg-[#131317]/90 px-5 py-2.5 backdrop-blur">
              <StatMetric
                label="Win Rate"
                value={fmtPct(build.winRate)}
                tone={wr >= 51 ? "text-[#4ade80]" : wr <= 49 ? "text-[#e57373]" : "text-white"}
              />
              <div className="h-6 w-px bg-white/[0.07]" />
              <StatMetric label="Pick Rate" value={fmtPct(build.pickRate)} />
              <div className="h-6 w-px bg-white/[0.07]" />
              <StatMetric label="Patch" value={build.patch} tone="text-[#a1a1aa]" />
            </div>

            {/* Primary Import Actions */}
            <div className="flex items-center gap-2">
              <button
                onClick={handleImportRunes}
                disabled={importing}
                className={`inline-flex h-9 items-center gap-2 rounded-lg px-4 text-xs font-semibold transition-all duration-150 active:scale-[0.98] ${
                  imported
                    ? "border border-[#4ade80]/35 bg-[#4ade80]/15 text-[#86efac]"
                    : "bg-[#f2f2f3] text-[#0e0e10] hover:bg-white"
                }`}
              >
                {imported ? <Check className="h-3.5 w-3.5" /> : <Download className="h-3.5 w-3.5" />}
                {importing ? "Importing..." : imported ? "Runes Imported" : "Import Runes"}
              </button>

              <button
                onClick={handleImportSpells}
                disabled={importingSpells}
                className={`inline-flex h-9 items-center gap-2 rounded-lg border px-3.5 text-xs font-medium transition-all duration-150 active:scale-[0.98] ${
                  spellsImported
                    ? "border-[#60a5fa]/35 bg-[#60a5fa]/15 text-[#93c5fd]"
                    : "border-white/[0.1] bg-[#18181d] text-[#e4e4e7] hover:border-white/[0.2] hover:bg-[#222229]"
                }`}
              >
                {spellsImported ? <Check className="h-3.5 w-3.5" /> : <Wand2 className="h-3.5 w-3.5" />}
                {importingSpells ? "Updating..." : spellsImported ? "Spells Set" : "Import Spells"}
              </button>
            </div>
          </div>
        </div>
      </div>

      {/* Main Content */}
      <div className="mx-auto max-w-[1180px] space-y-5 px-6 py-5">
        {/* ==============================================================
            1. UNIFIED MASTER BUILD CARD (dpm.lol above-the-fold layout!)
               Left: Authentic Rune Matrix | Middle: Spells + Priority | Right: Items Flow
           ============================================================== */}
        <section className="overflow-hidden rounded-2xl border border-white/[0.07] bg-[#131317]">
          <div className="grid grid-cols-1 divide-y divide-white/[0.06] lg:grid-cols-12 lg:divide-x lg:divide-y-0">
            {/* LEFT (5 cols): Real Client-Authentic Spatial Rune Matrix */}
            <div className="p-5 lg:col-span-5">
              <div className="mb-3 flex items-center justify-between">
                <h2 className="text-xs font-semibold text-[#e4e4e7]">Runes</h2>
                <span className="text-[11px] text-[#71717a]">{build.runes.name}</span>
              </div>
              <RuneMatrix runes={build.runes} catalog={catalog} />
            </div>

            {/* MIDDLE (2.5 cols -> 3 cols): Summoner Spells + Skill Priority */}
            <div className="flex flex-col justify-center gap-7 p-5 lg:col-span-3">
              {/* Summoner Spells */}
              <div className="flex flex-col items-center text-center">
                <div className="mb-3 text-xs font-semibold text-[#e4e4e7]">
                  Summoner Spells
                </div>
                <div className="flex items-center gap-3">
                  {build.summonerSpells.map((sid) => {
                    const spell = catalog.spells.get(sid);
                    return (
                      <div key={sid} className="flex flex-col items-center gap-1.5">
                        <div
                          title={spell?.name ?? `Spell #${sid}`}
                          className="h-12 w-12 overflow-hidden rounded-xl border border-white/[0.12] bg-[#1b1b21] shadow-md transition-transform duration-150 hover:-translate-y-0.5 hover:border-white/30"
                        >
                          {spell?.iconUrl && (
                            <img
                              src={spell.iconUrl}
                              alt={spell.name}
                              className="h-full w-full object-cover"
                            />
                          )}
                        </div>
                        <span className="text-[11px] text-[#8e8e98]">
                          {spell?.name ?? `#${sid}`}
                        </span>
                      </div>
                    );
                  })}
                </div>
              </div>

              <div className="h-px w-full bg-white/[0.06]" />

              {/* Skill Max Priority */}
              <div className="flex flex-col items-center text-center">
                <div className="mb-3 text-xs font-semibold text-[#e4e4e7]">
                  Skill Priority
                </div>
                <div className="flex items-center gap-2">
                  {maxOrder.map((sk, idx) => (
                    <div key={sk} className="flex items-center gap-2">
                      <span
                        className={`flex h-10 w-10 items-center justify-center rounded-xl border font-mono text-sm font-bold shadow-sm transition-transform duration-150 hover:-translate-y-0.5 ${SKILL_COLORS[sk].badge}`}
                      >
                        {sk}
                      </span>
                      {idx < maxOrder.length - 1 && (
                        <ChevronRight className="h-4 w-4 text-[#52525b]" />
                      )}
                    </div>
                  ))}
                </div>
                <div className="mt-2.5 font-mono text-[11px] text-[#71717a]">
                  Lv 1–3: {build.skillOrder.slice(0, 3).join(" → ")}
                </div>
              </div>
            </div>

            {/* RIGHT (4 cols): Starter + Boots + Core Flow + Situational */}
            <div className="flex flex-col justify-between gap-4 p-5 lg:col-span-4">
              {/* Top row: Starter & Boots */}
              <div className="flex flex-wrap items-start justify-between gap-4">
                <div>
                  <div className="mb-2 text-[11px] font-medium text-[#71717a]">
                    Starting Items
                  </div>
                  <div className="flex items-center gap-2">
                    {build.items.starter.map((id, idx) => (
                      <ItemIconTile
                        key={`${id}-${idx}`}
                        id={id}
                        size="sm"
                        catalog={catalog}
                        onHover={setHoveredItemId}
                      />
                    ))}
                  </div>
                </div>

                <div>
                  <div className="mb-2 text-[11px] font-medium text-[#71717a]">Boots</div>
                  <div className="flex items-center gap-2">
                    {build.items.boots.map((id, idx) => (
                      <ItemIconTile
                        key={`${id}-${idx}`}
                        id={id}
                        size="sm"
                        catalog={catalog}
                        onHover={setHoveredItemId}
                      />
                    ))}
                  </div>
                </div>
              </div>

              {/* Core Build Progression */}
              <div className="border-t border-white/[0.06] pt-4">
                <div className="mb-2.5 text-[11px] font-medium text-[#e4e4e7]">
                  Core Build
                </div>
                <div className="flex flex-wrap items-center gap-2">
                  {build.items.core.map((id, idx) => (
                    <div key={`${id}-${idx}`} className="flex items-center gap-2">
                      <ItemIconTile
                        id={id}
                        size="md"
                        catalog={catalog}
                        onHover={setHoveredItemId}
                      />
                      {idx < build.items.core.length - 1 && (
                        <ArrowRight className="mb-4 h-3.5 w-3.5 text-[#52525b]" />
                      )}
                    </div>
                  ))}
                </div>
              </div>

              {/* Situational Options */}
              <div className="border-t border-white/[0.06] pt-4">
                <div className="mb-2 text-[11px] font-medium text-[#71717a]">
                  Situational 4th / 5th
                </div>
                <div className="flex flex-wrap items-center gap-2">
                  {build.items.situational.map((id, idx) => (
                    <ItemIconTile
                      key={`${id}-${idx}`}
                      id={id}
                      size="sm"
                      catalog={catalog}
                      onHover={setHoveredItemId}
                    />
                  ))}
                </div>
              </div>

              {/* Fixed-Height Item Hover Caption */}
              <div className="min-h-[20px] truncate border-t border-white/[0.05] pt-2 text-[11px] text-[#8e8e98]">
                {hoveredItem ? (
                  <span>
                    <strong className="font-medium text-white">{hoveredItem.name}</strong>
                    <span className="ml-1.5 font-mono text-[#e6b968]">{hoveredItem.gold}g</span>
                    {hoveredItem.plaintext ? ` — ${hoveredItem.plaintext}` : ""}
                  </span>
                ) : (
                  <span className="text-[#52525b]">Hover any item for stats & cost</span>
                )}
              </div>
            </div>
          </div>
        </section>

        {/* ==============================================================
            2. MATCHUPS — Tall Champion Loading-Screen Cards (like dpm.lol!)
           ============================================================== */}
        {build.matchups.length > 0 && (
          <section className="rounded-2xl border border-white/[0.07] bg-[#131317] p-5">
            <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
              <MatchupArtStrip
                title="Strong Against"
                accent="text-[#4ade80]"
                items={favorable.length > 0 ? favorable : build.matchups.slice(0, 4)}
                catalog={catalog}
                onSelect={(id) => onSelectChampion(id, role)}
              />
              <MatchupArtStrip
                title="Weak Against"
                accent="text-[#e57373]"
                items={counters.length > 0 ? counters : build.matchups.slice(4, 8)}
                catalog={catalog}
                onSelect={(id) => onSelectChampion(id, role)}
              />
            </div>
          </section>
        )}

        {/* ==============================================================
            3. FULL SKILL LEVELING MATRIX (Lv 1–18)
           ============================================================== */}
        <section className="rounded-2xl border border-white/[0.07] bg-[#131317] p-5">
          <div className="mb-4 flex items-center justify-between">
            <h2 className="text-xs font-semibold text-[#e4e4e7]">Skill Order (Lv 1–18)</h2>
            <span className="text-[11px] text-[#71717a]">
              Max {maxOrder.join(" › ")}
            </span>
          </div>
          <div className="overflow-x-auto">
            <div className="min-w-[620px] space-y-1.5">
              <div className="grid grid-cols-[26px_repeat(18,minmax(0,1fr))] gap-1.5 text-center font-mono text-[10px] text-[#71717a]">
                <div />
                {Array.from({ length: 18 }, (_, i) => (
                  <div key={i}>{i + 1}</div>
                ))}
              </div>
              {SKILL_ROWS.map((skill) => (
                <div
                  key={skill}
                  className="grid grid-cols-[26px_repeat(18,minmax(0,1fr))] items-center gap-1.5"
                >
                  <div className={`font-mono text-xs font-semibold ${SKILL_COLORS[skill].label}`}>
                    {skill}
                  </div>
                  {build.skillOrder.slice(0, 18).map((chosen, lvl) => {
                    const active = chosen === skill;
                    return (
                      <div
                        key={lvl}
                        className={`flex h-7 items-center justify-center rounded-md border font-mono text-[11px] font-semibold transition-transform duration-100 ${
                          active
                            ? `${SKILL_COLORS[skill].cell} hover:scale-105`
                            : "border-transparent bg-white/[0.03] text-transparent"
                        }`}
                      >
                        {active ? skill : "·"}
                      </div>
                    );
                  })}
                </div>
              ))}
            </div>
          </div>
        </section>

        {/* 4. ARAM MAYHEM AUGMENTS (shown only in ARAM Mayhem mode) */}
        {mode === "aramMayhem" && build.augments.length > 0 && (
          <section className="rounded-2xl border border-white/[0.07] bg-[#131317] p-5">
            <h2 className="mb-4 text-xs font-semibold text-[#e4e4e7]">
              Best ARAM Mayhem Augments
            </h2>
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
              {build.augments.map((rec) => {
                const info = catalog.augments.get(rec.augmentId);
                return (
                  <div
                    key={rec.augmentId}
                    className="rounded-xl border border-white/[0.06] bg-[#17171c] p-3.5 transition-colors hover:border-white/[0.14]"
                  >
                    <div className="flex items-start justify-between gap-2">
                      <div className="flex items-center gap-2.5 min-w-0">
                        <TierShield tier={rec.tier} size="sm" />
                        <div className="min-w-0">
                          <div className="truncate text-[13px] font-medium text-white">
                            {info?.name ?? `Augment #${rec.augmentId}`}
                          </div>
                          <span
                            className={`mt-1 inline-flex rounded border px-1.5 py-0.2 text-[10px] capitalize ${rarityBadgeClass(
                              rec.rarity
                            )}`}
                          >
                            {rec.rarity}
                          </span>
                        </div>
                      </div>
                      <span className="shrink-0 font-mono text-xs font-semibold text-[#4ade80] tabular-nums">
                        {fmtPct(rec.winRate)}
                      </span>
                    </div>
                    {rec.synergyNote && (
                      <p className="mt-2.5 text-[11.5px] leading-relaxed text-[#8e8e98]">
                        {rec.synergyNote}
                      </p>
                    )}
                  </div>
                );
              })}
            </div>
          </section>
        )}
      </div>

      <CommandPalette
        open={switcherOpen}
        catalog={catalog}
        title="Switch Champion"
        placeholder="Search champion..."
        onClose={() => setSwitcherOpen(false)}
        onSelectChampion={(cid) => onSelectChampion(cid, role)}
      />
    </div>
  );
}

function StatMetric({
  label,
  value,
  tone = "text-white",
}: {
  label: string;
  value: string;
  tone?: string;
}) {
  return (
    <div className="text-center">
      <div className={`font-mono text-[15px] font-semibold tabular-nums ${tone}`}>
        {value}
      </div>
      <div className="mt-0.5 text-[10.5px] text-[#71717a]">{label}</div>
    </div>
  );
}

function ItemIconTile({
  id,
  size,
  catalog,
  onHover,
}: {
  id: number;
  size: "sm" | "md";
  catalog: CatalogIndex;
  onHover: (id: number | null) => void;
}) {
  const item = catalog.items.get(id);
  const dim = size === "md" ? "h-12 w-12" : "h-10 w-10";
  return (
    <div
      onMouseEnter={() => onHover(id)}
      onMouseLeave={() => onHover(null)}
      className="group flex flex-col items-center gap-1"
    >
      <div
        className={`${dim} overflow-hidden rounded-lg border border-white/[0.12] bg-[#1b1b21] shadow-sm transition-all duration-150 group-hover:-translate-y-0.5 group-hover:border-white/35`}
      >
        {item?.iconUrl && (
          <img src={item.iconUrl} alt={item.name} className="h-full w-full object-cover" />
        )}
      </div>
      {item && (
        <span className="font-mono text-[10px] text-[#71717a] tabular-nums group-hover:text-[#e6b968]">
          {item.gold}g
        </span>
      )}
    </div>
  );
}

/**
 * dpm.lol-inspired tall champion loading-screen artwork matchup cards.
 */
function MatchupArtStrip({
  title,
  accent,
  items,
  catalog,
  onSelect,
}: {
  title: string;
  accent: string;
  items: ChampionBuild_Serialize["matchups"];
  catalog: CatalogIndex;
  onSelect: (id: ChampionId) => void;
}) {
  if (items.length === 0) return null;
  return (
    <div>
      <div className={`mb-3 text-xs font-semibold ${accent}`}>{title}</div>
      <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-4">
        {items.slice(0, 4).map((m) => {
          const opp = catalog.champions.get(m.opponentId);
          const delta = m.delta ?? 0;
          return (
            <button
              key={m.opponentId}
              onClick={() => onSelect(m.opponentId)}
              className="group relative h-36 overflow-hidden rounded-xl border border-white/[0.08] bg-[#18181e] text-left transition-all duration-200 hover:-translate-y-1 hover:border-white/25"
            >
              {opp?.key ? (
                <img
                  src={champLoadingUrl(opp.key)}
                  alt={opp.name}
                  className="h-full w-full object-cover object-top transition-transform duration-300 group-hover:scale-105"
                  loading="lazy"
                />
              ) : opp?.iconUrl ? (
                <img
                  src={opp.iconUrl}
                  alt={opp.name}
                  className="h-full w-full object-cover"
                  loading="lazy"
                />
              ) : null}

              {/* Clean bottom scrim for crisp stat readability */}
              <div className="pointer-events-none absolute inset-0 bg-gradient-to-t from-[#0b0b0e] via-[#0b0b0e]/45 to-transparent" />

              <div className="absolute inset-x-0 bottom-0 p-2.5">
                <div className="truncate text-xs font-semibold text-white">
                  {opp?.name ?? `#${m.opponentId}`}
                </div>
                <div className="mt-0.5 flex items-baseline justify-between font-mono text-[11px] tabular-nums">
                  <span className="text-[#d4d4d8]">{fmtPct(m.winRate)}</span>
                  <span
                    className={`font-semibold ${
                      delta >= 0 ? "text-[#4ade80]" : "text-[#e57373]"
                    }`}
                  >
                    {fmtDelta(m.delta)}
                  </span>
                </div>
                <div className="font-mono text-[9.5px] text-[#71717a] tabular-nums">
                  {fmtInt(m.matches)} games
                </div>
              </div>
            </button>
          );
        })}
      </div>
    </div>
  );
}
