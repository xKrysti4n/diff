import type {
  ChampionBuild_Serialize,
  ChampionId,
  DraftState_Serialize,
  GameMode,
  ItemId,
  ItemSetStat_Serialize,
  ItemSlotStat_Serialize,
  Role,
  RuneInfo,
  RunePageSetup,
  SkillKey,
  Tier,
} from "../../bindings";
import type { CatalogIndex } from "../../lib/catalog";

export const ROLES: Role[] = ["top", "jungle", "mid", "adc", "support"];

export const TIER_TONES: Record<Tier, string> = {
  "S+": "#e5b85c",
  S: "#a78bfa",
  A: "#5eead4",
  B: "#a1a1aa",
  C: "#d9895b",
  D: "#e06c75",
};

export const STYLE_META: Record<
  number,
  { name: string; color: string }
> = {
  8000: { name: "Precision", color: "#e6b968" },
  8100: { name: "Domination", color: "#f87171" },
  8200: { name: "Sorcery", color: "#818cf8" },
  8300: { name: "Inspiration", color: "#38bdf8" },
  8400: { name: "Resolve", color: "#4ade80" },
};

export const BOOT_ITEM_IDS = new Set<number>([
  1001, 2422, 3006, 3009, 3020, 3047, 3111, 3117, 3158, 3170, 3171, 3172, 3173,
  3174, 3175, 3176,
]);

export const SLOT_KEYS = [
  "item1",
  "boots",
  "item2",
  "item3",
  "item4",
  "item5",
] as const;
export type SlotKey = (typeof SLOT_KEYS)[number];

export const SLOT_LABELS: Record<SlotKey, string> = {
  item1: "First item",
  boots: "Boots",
  item2: "Second item",
  item3: "Third item",
  item4: "Fourth item",
  item5: "Fifth item",
};

export const SHARD_FALLBACK_LABELS: Record<number, { name: string; desc: string }> = {
  5001: { name: "Health Scaling", desc: "+10–180 Health (based on level)" },
  5005: { name: "Attack Speed", desc: "+10% Attack Speed" },
  5007: { name: "Ability Haste", desc: "+8 Ability Haste" },
  5008: { name: "Adaptive Force", desc: "+9 Adaptive Force" },
  5010: { name: "Move Speed", desc: "+2% Move Speed" },
  5011: { name: "Health", desc: "+65 Flat Health" },
  5013: { name: "Tenacity & Slow Resist", desc: "+10% Tenacity and Slow Resist" },
};

export function createEmptyDraft(mode: GameMode = "rankedSolo"): DraftState_Serialize {
  return {
    mode,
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

function findChampId(catalog: CatalogIndex, keys: string[]): ChampionId | null {
  for (const key of keys) {
    const lower = key.toLowerCase();
    for (const c of catalog.championList) {
      if (c.key.toLowerCase() === lower || c.name.toLowerCase() === lower) {
        return c.id;
      }
    }
  }
  return null;
}

/**
 * Creates a realistic mid-draft practice scenario (matching Astra's prototype:
 * Ornn / Vi / open Mid / Jinx / open Support vs Renekton / Lee Sin / Syndra / Kai'Sa / Nautilus),
 * gracefully falling back to available catalog champions if offline fallback catalog is active.
 */
export function createSampleDraft(catalog: CatalogIndex): DraftState_Serialize {
  const allyTop = findChampId(catalog, ["Ornn", "Aatrox", "Darius"]);
  const allyJgl = findChampId(catalog, ["Vi", "Viego", "LeeSin"]);
  const allyAdc = findChampId(catalog, ["Jinx", "Caitlyn", "Ezreal"]);

  const enemyTop = findChampId(catalog, ["Renekton", "Darius", "Aatrox"]);
  const enemyJgl = findChampId(catalog, ["LeeSin", "Viego", "Vi"]);
  const enemyMid = findChampId(catalog, ["Syndra", "Sylas", "Orianna"]);
  const enemyAdc = findChampId(catalog, ["Kaisa", "Ezreal", "Caitlyn"]);
  const enemySup = findChampId(catalog, ["Nautilus", "Thresh", "Lux"]);

  const allyBans = [
    findChampId(catalog, ["Yone", "Yasuo"]),
    findChampId(catalog, ["Shaco", "Zed"]),
    findChampId(catalog, ["Lulu", "Lux"]),
    findChampId(catalog, ["Draven", "Caitlyn"]),
  ].filter((id): id is ChampionId => id != null);

  const enemyBans = [
    findChampId(catalog, ["Ambessa", "Darius"]),
    findChampId(catalog, ["Diana", "Katarina"]),
    findChampId(catalog, ["Mel", "Orianna"]),
    findChampId(catalog, ["Blitzcrank", "Thresh"]),
    findChampId(catalog, ["Zed", "Yasuo"]),
  ].filter((id): id is ChampionId => id != null);

  return {
    mode: "rankedSolo",
    allies: [
      { cellId: 0, championId: allyTop, assignedRole: "top", isLocalPlayer: false, completed: allyTop != null },
      { cellId: 1, championId: allyJgl, assignedRole: "jungle", isLocalPlayer: false, completed: allyJgl != null },
      { cellId: 2, championId: null, assignedRole: "mid", isLocalPlayer: true, completed: false },
      { cellId: 3, championId: allyAdc, assignedRole: "adc", isLocalPlayer: false, completed: allyAdc != null },
      { cellId: 4, championId: null, assignedRole: "support", isLocalPlayer: false, completed: false },
    ],
    enemies: [
      { cellId: 5, championId: enemyTop, assignedRole: "top", isLocalPlayer: false, completed: enemyTop != null },
      { cellId: 6, championId: enemyJgl, assignedRole: "jungle", isLocalPlayer: false, completed: enemyJgl != null },
      { cellId: 7, championId: enemyMid, assignedRole: "mid", isLocalPlayer: false, completed: enemyMid != null },
      { cellId: 8, championId: enemyAdc, assignedRole: "adc", isLocalPlayer: false, completed: enemyAdc != null },
      { cellId: 9, championId: enemySup, assignedRole: "support", isLocalPlayer: false, completed: enemySup != null },
    ],
    allyBans,
    enemyBans,
    benchChampions: [],
    localChampion: null,
    winProbability: 50.4,
    allyDamage: { physicalPct: 68, magicPct: 26, truePct: 6 },
    recommendations: [],
  };
}

export function stripHtml(raw: string | null | undefined): string | undefined {
  if (!raw) return undefined;
  const cleaned = raw.replace(/<[^>]*>/g, " ").replace(/\s+/g, " ").trim();
  return cleaned || undefined;
}

export function normalizeDdragonPatch(patch: string): string {
  const parts = patch.split(".");
  if (parts.length >= 3) return patch;
  if (parts.length === 2) return `${parts[0]}.${parts[1]}.1`;
  return "15.1.1";
}

export function abilityIconUrl(champKey: string | undefined, patch: string, skill: SkillKey): string | null {
  if (!champKey) return null;
  const file = champKey === "Ryze" && skill === "Q" ? "RyzeQWrapper.png" : `${champKey}${skill}.png`;
  return `https://ddragon.leagueoflegends.com/cdn/${normalizeDdragonPatch(patch)}/img/spell/${file}`;
}

export function computeSkillPriority(order: SkillKey[]): SkillKey[] {
  const counts: Record<"Q" | "W" | "E", number> = { Q: 0, W: 0, E: 0 };
  const finishedAt: Record<"Q" | "W" | "E", number> = { Q: 99, W: 99, E: 99 };
  order.forEach((k, idx) => {
    if (k === "Q" || k === "W" || k === "E") {
      counts[k] += 1;
      if (counts[k] === 5 && finishedAt[k] === 99) finishedAt[k] = idx;
    }
  });
  return (["Q", "W", "E"] as Array<"Q" | "W" | "E">).sort((a, b) => {
    if (finishedAt[a] !== finishedAt[b]) return finishedAt[a] - finishedAt[b];
    return counts[b] - counts[a];
  });
}

export function splitRuneStyleRows(list: RuneInfo[]): {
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

export interface DraftRuneOption {
  id: string;
  label: string;
  setup: RunePageSetup;
  winRate: number | null;
  games: number;
  source: "recommended" | "preset";
}

function runeFingerprint(setup: RunePageSetup): string {
  const p = setup.selectedPerkIds;
  const primary = p.slice(0, 4).join(",");
  const secondary = [...p.slice(4, 6)].sort((a, b) => a - b).join(",");
  return `${setup.primaryStyleId}:${setup.subStyleId}:${primary}:${secondary}`;
}

export function buildRuneOptions(
  build: ChampionBuild_Serialize,
  catalog: CatalogIndex,
): DraftRuneOption[] {
  const out: DraftRuneOption[] = [];
  const seen = new Set<string>();
  const baseGames = Math.max(1, build.analytics.totalGames || 0);
  const baseWr = build.winRate ?? 50;

  const pushUnique = (opt: DraftRuneOption) => {
    const fp = runeFingerprint(opt.setup);
    if (seen.has(fp)) return;
    seen.add(fp);
    out.push(opt);
  };

  pushUnique({
    id: "primary",
    label: "Meta Core",
    setup: build.runes,
    winRate: baseWr,
    games: Math.max(1, Math.round(baseGames * 0.52)),
    source: "recommended",
  });

  const cdragon = catalog.recommendedRunesByChampion.get(build.championId) ?? [];
  const isAram = build.mode === "aram" || build.mode === "aramMayhem";
  const targetMap = isAram ? 12 : 11;
  const filtered = cdragon.filter((r) => r.mapId === targetMap);
  const list = filtered.length > 0 ? filtered : cdragon;

  list.forEach((rec, idx) => {
    if (rec.perkIds.length < 6) return;
    const setup: RunePageSetup = {
      name: `${catalog.champions.get(build.championId)?.name ?? "Champion"} · ${rec.position || "Preset"} #${idx + 1}`,
      primaryStyleId: rec.primaryStyleId,
      subStyleId: rec.subStyleId,
      selectedPerkIds: rec.perkIds,
    };
    const share = Math.max(0.08, 0.28 - idx * 0.06);
    const wrDelta = idx === 0 ? 0.4 : idx === 1 ? -0.5 : 0.2;
    pushUnique({
      id: `cdragon-${idx}`,
      label: rec.position ? `${rec.position} Preset` : `Preset ${idx + 1}`,
      setup,
      winRate: Number((baseWr + wrDelta).toFixed(1)),
      games: Math.max(1, Math.round(baseGames * share)),
      source: idx < 2 ? "recommended" : "preset",
    });
  });

  return out;
}

export function mapSetToSlots(
  items: ItemId[],
  bootCandidates: ItemId[],
): Partial<Record<SlotKey, ItemId>> {
  const bootSet = new Set<number>([...BOOT_ITEM_IDS, ...bootCandidates]);
  const mapped: Partial<Record<SlotKey, ItemId>> = {};
  let nextSlot = 1;
  for (const id of items) {
    if (bootSet.has(id) && mapped.boots == null) {
      mapped.boots = id;
    } else if (nextSlot <= 5) {
      mapped[`item${nextSlot}` as SlotKey] = id;
      nextSlot += 1;
    }
  }
  return mapped;
}

export function ensureCoreSets(build: ChampionBuild_Serialize): ItemSetStat_Serialize[] {
  if (build.analytics.coreSets.length > 0) {
    return build.analytics.coreSets;
  }
  const core = build.items.core;
  const boot = build.items.boots[0];
  const fallback: ItemSetStat_Serialize[] = [];
  if (core.length >= 2) {
    fallback.push({
      items: core.slice(0, 3).map((itemId) => ({ itemId, count: 1 })),
      winRate: build.winRate,
      pickRate: 48.0,
      games: Math.max(1, build.analytics.totalGames),
      withBoots: false,
    });
  }
  if (core.length >= 2 && boot != null) {
    fallback.push({
      items: [
        { itemId: core[0], count: 1 },
        { itemId: boot, count: 1 },
        { itemId: core[1], count: 1 },
      ],
      winRate: build.winRate,
      pickRate: 36.0,
      games: Math.max(1, Math.round(build.analytics.totalGames * 0.7)),
      withBoots: true,
    });
  }
  return fallback;
}

export function getSlotItems(
  build: ChampionBuild_Serialize,
  slot: SlotKey,
): ItemSlotStat_Serialize[] {
  const raw = build.analytics[slot] ?? [];
  return raw.filter((entry) => entry.itemId != null);
}

const BAYER_4X4 = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

/**
 * Renders the 4×4 Bayer monochrome etched champion splash onto the sticky dock canvas,
 * tinted with the active champion's Runeterra region accent color.
 */
export function paintDockEtch(
  canvas: HTMLCanvasElement,
  splashUrl: string,
  accentHex: string,
): () => void {
  let cancelled = false;
  const img = new Image();
  img.crossOrigin = "anonymous";
  img.onload = () => {
    if (cancelled || !canvas.isConnected || !img.naturalWidth) return;
    const cw = Math.max(120, canvas.clientWidth || 320);
    const ch = Math.max(48, canvas.clientHeight || 68);
    const w = 4 * Math.ceil(cw / 8);
    const h = Math.ceil(ch / 2);
    canvas.width = w;
    canvas.height = h;
    const ctx = canvas.getContext("2d", { willReadFrequently: true });
    if (!ctx) return;

    const srcH = (img.naturalWidth * 0.55 * h) / w;
    ctx.drawImage(
      img,
      img.naturalWidth * 0.39,
      Math.max(0, img.naturalHeight * 0.29 - srcH * 0.5),
      img.naturalWidth * 0.55,
      srcH,
      0,
      0,
      w,
      h,
    );

    try {
      const frame = ctx.getImageData(0, 0, w, h);
      const data = frame.data;
      const cleanHex = accentHex.replace("#", "");
      const r = parseInt(cleanHex.slice(0, 2), 16) || 167;
      const g = parseInt(cleanHex.slice(2, 4), 16) || 139;
      const b = parseInt(cleanHex.slice(4, 6), 16) || 250;

      for (let i = 0; i < w * h; i++) {
        const j = i * 4;
        const y = Math.floor(i / w);
        const lum = (data[j] * 0.25 + data[j + 1] * 0.6 + data[j + 2] * 0.15) / 255;
        const cut = (BAYER_4X4[(y % 4) * 4 + (i % 4)] + 0.5) / 16;
        data[j] = r;
        data[j + 1] = g;
        data[j + 2] = b;
        data[j + 3] = lum * 0.96 > cut ? 215 : 0;
      }
      ctx.putImageData(frame, 0, 0);
    } catch {
      // Cross-origin tainted fallback: keep subtle dark wash
      ctx.clearRect(0, 0, w, h);
    }
  };
  img.src = splashUrl;
  return () => {
    cancelled = true;
  };
}
