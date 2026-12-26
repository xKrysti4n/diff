import type {
  AugmentId,
  AugmentInfo,
  ChampionId,
  ChampionSummary,
  ItemId,
  ItemInfo,
  RuneId,
  RuneInfo,
  StaticCatalog,
  SummonerSpellId,
  SummonerSpellInfo,
} from "../bindings";

export interface CatalogIndex {
  patch: string;
  champions: Map<ChampionId, ChampionSummary>;
  items: Map<ItemId, ItemInfo>;
  runes: Map<RuneId, RuneInfo>;
  runesByStyle: Map<number, RuneInfo[]>;
  spells: Map<SummonerSpellId, SummonerSpellInfo>;
  augments: Map<AugmentId, AugmentInfo>;
  championList: ChampionSummary[];
  augmentList: AugmentInfo[];
}

export function indexCatalog(catalog: StaticCatalog | null): CatalogIndex {
  if (!catalog) {
    return {
      patch: "—",
      champions: new Map(),
      items: new Map(),
      runes: new Map(),
      runesByStyle: new Map(),
      spells: new Map(),
      augments: new Map(),
      championList: [],
      augmentList: [],
    };
  }

  const runesByStyle = new Map<number, RuneInfo[]>();
  for (const r of catalog.runes) {
    const arr = runesByStyle.get(r.styleId);
    if (arr) arr.push(r);
    else runesByStyle.set(r.styleId, [r]);
  }

  return {
    patch: catalog.patch,
    champions: new Map(catalog.champions.map((c) => [c.id, c])),
    items: new Map(catalog.items.map((i) => [i.id, i])),
    runes: new Map(catalog.runes.map((r) => [r.id, r])),
    runesByStyle,
    spells: new Map(catalog.summonerSpells.map((s) => [s.id, s])),
    augments: new Map(catalog.augments.map((a) => [a.id, a])),
    championList: catalog.champions,
    augmentList: catalog.augments,
  };
}
