use std::collections::HashMap;

use async_trait::async_trait;
use diff_types::{
    AugmentId, AugmentRarity, AugmentRecommendation, ChampionBuild, ChampionId, GameMode,
    ItemBuildPath, ItemId, MatchupEntry, Role, RuneId, RunePageSetup, SkillKey, SummonerSpellId,
    Tier, TierListEntry, TierListFilter,
};

use crate::{CoreError, MetaDataProvider};

pub struct LocalJsonMetaProvider {
    ranked_entries: Vec<TierListEntry>,
    aram_entries: Vec<TierListEntry>,
    mayhem_entries: Vec<TierListEntry>,
    builds: HashMap<ChampionId, ChampionBuildTemplate>,
    global_augments: Vec<AugmentRecommendation>,
}

#[derive(Clone)]
struct ChampionBuildTemplate {
    primary_role: Role,
    win_rate: f32,
    pick_rate: f32,
    runes: RunePageSetup,
    spells: [SummonerSpellId; 2],
    skill_order: Vec<SkillKey>,
    items: ItemBuildPath,
    matchups: Vec<MatchupEntry>,
    augments: Vec<AugmentRecommendation>,
}

impl LocalJsonMetaProvider {
    pub fn new() -> Self {
        let ranked_entries = vec![
            entry(103, Some(Role::Mid), Tier::SPlus, 52.8, 12.4, 9.1, 48_920),
            entry(266, Some(Role::Top), Tier::SPlus, 52.1, 10.8, 14.3, 41_210),
            entry(222, Some(Role::Adc), Tier::SPlus, 52.6, 15.2, 6.4, 62_400),
            entry(234, Some(Role::Jungle), Tier::S, 51.7, 11.9, 12.8, 44_105),
            entry(412, Some(Role::Support), Tier::S, 51.4, 13.1, 8.7, 51_300),
            entry(145, Some(Role::Adc), Tier::S, 51.2, 18.6, 7.2, 74_890),
            entry(64, Some(Role::Jungle), Tier::A, 50.6, 14.3, 11.5, 53_120),
            entry(122, Some(Role::Top), Tier::S, 51.9, 8.9, 19.4, 34_800),
            entry(517, Some(Role::Mid), Tier::S, 51.5, 9.7, 13.6, 39_420),
            entry(111, Some(Role::Support), Tier::A, 50.9, 9.4, 10.2, 36_110),
            entry(61, Some(Role::Mid), Tier::A, 50.8, 6.8, 2.9, 27_450),
            entry(51, Some(Role::Adc), Tier::A, 50.5, 13.4, 15.1, 49_800),
            entry(254, Some(Role::Jungle), Tier::A, 51.0, 7.2, 4.1, 28_640),
            entry(157, Some(Role::Mid), Tier::B, 49.6, 11.2, 17.8, 42_900),
            entry(238, Some(Role::Mid), Tier::B, 49.4, 9.5, 22.3, 35_760),
            entry(99, Some(Role::Support), Tier::B, 49.8, 10.1, 8.9, 38_200),
            entry(81, Some(Role::Adc), Tier::B, 49.2, 16.4, 5.8, 61_500),
            entry(55, Some(Role::Mid), Tier::C, 48.7, 6.3, 9.4, 24_110),
        ];

        let aram_entries = vec![
            entry(222, None, Tier::SPlus, 55.4, 9.8, 0.0, 31_200),
            entry(99, None, Tier::SPlus, 54.9, 10.4, 0.0, 34_800),
            entry(103, None, Tier::S, 53.6, 8.2, 0.0, 26_100),
            entry(51, None, Tier::S, 53.2, 9.1, 0.0, 29_400),
            entry(61, None, Tier::S, 52.9, 6.7, 0.0, 21_500),
            entry(111, None, Tier::A, 52.3, 7.4, 0.0, 24_200),
            entry(266, None, Tier::A, 51.8, 6.9, 0.0, 22_800),
            entry(145, None, Tier::A, 51.6, 9.5, 0.0, 30_100),
            entry(81, None, Tier::A, 51.2, 10.2, 0.0, 32_900),
            entry(412, None, Tier::A, 51.0, 7.8, 0.0, 25_600),
            entry(517, None, Tier::B, 50.4, 6.4, 0.0, 20_400),
            entry(122, None, Tier::B, 50.1, 5.9, 0.0, 18_700),
            entry(55, None, Tier::B, 49.5, 6.1, 0.0, 19_200),
            entry(234, None, Tier::B, 49.3, 5.7, 0.0, 17_900),
            entry(157, None, Tier::C, 48.4, 6.8, 0.0, 21_100),
            entry(64, None, Tier::C, 48.1, 5.2, 0.0, 16_400),
            entry(238, None, Tier::C, 47.9, 5.8, 0.0, 18_050),
            entry(254, None, Tier::B, 49.9, 4.9, 0.0, 15_300),
        ];

        let mayhem_entries = vec![
            entry(222, None, Tier::SPlus, 57.2, 11.4, 0.0, 19_400),
            entry(103, None, Tier::SPlus, 56.1, 9.8, 0.0, 16_850),
            entry(517, None, Tier::SPlus, 55.8, 8.7, 0.0, 15_100),
            entry(266, None, Tier::S, 54.9, 8.1, 0.0, 14_200),
            entry(145, None, Tier::S, 54.5, 10.6, 0.0, 18_300),
            entry(99, None, Tier::S, 54.1, 9.9, 0.0, 17_050),
            entry(55, None, Tier::S, 53.8, 7.6, 0.0, 13_100),
            entry(122, None, Tier::A, 53.2, 6.9, 0.0, 11_900),
            entry(61, None, Tier::A, 52.8, 6.4, 0.0, 10_800),
            entry(234, None, Tier::A, 52.4, 7.2, 0.0, 12_400),
            entry(51, None, Tier::A, 52.1, 8.8, 0.0, 15_020),
            entry(111, None, Tier::A, 51.9, 7.0, 0.0, 12_050),
            entry(81, None, Tier::B, 51.1, 9.2, 0.0, 15_700),
            entry(412, None, Tier::B, 50.8, 7.1, 0.0, 12_150),
            entry(157, None, Tier::B, 50.3, 6.5, 0.0, 11_200),
            entry(254, None, Tier::B, 50.0, 5.4, 0.0, 9_300),
            entry(238, None, Tier::C, 49.2, 5.9, 0.0, 10_100),
            entry(64, None, Tier::C, 48.8, 4.8, 0.0, 8_200),
        ];

        let global_augments = vec![
            aug(9001, AugmentRarity::Prismatic, Tier::SPlus, 58.9, 14.2, Some("Massive burst spike with AP crit scaling")),
            aug(9003, AugmentRarity::Prismatic, Tier::SPlus, 58.1, 12.8, Some("Infinite kiting & Attack Speed ramp for Marksmen")),
            aug(9002, AugmentRarity::Prismatic, Tier::S, 56.7, 11.4, Some("Near-permanent basic ability uptime on fighters")),
            aug(9005, AugmentRarity::Prismatic, Tier::S, 56.3, 10.9, Some("Converts Rabadon AP into 100+ Ability Haste")),
            aug(9004, AugmentRarity::Prismatic, Tier::A, 54.8, 9.7, Some("Dominant frontline scaling with HP items")),
            aug(9006, AugmentRarity::Prismatic, Tier::A, 54.1, 8.6, Some("Untargetable backline access + on-hit procs")),
            aug(8001, AugmentRarity::Gold, Tier::SPlus, 56.4, 16.5, Some("Universal tempo boost for every caster")),
            aug(8006, AugmentRarity::Gold, Tier::S, 55.7, 13.4, Some("Chain resets in chaotic ARAM Mayhem fights")),
            aug(8002, AugmentRarity::Gold, Tier::S, 55.2, 12.1, Some("Safe DPS spacing outranging enemy mages")),
            aug(8004, AugmentRarity::Gold, Tier::A, 54.0, 11.8, Some("Free 150+ AP by mid-game in constant 5v5s")),
            aug(8003, AugmentRarity::Gold, Tier::A, 53.5, 10.2, Some("Sustains through poke on low-CD skirmishers")),
            aug(8005, AugmentRarity::Gold, Tier::B, 52.3, 8.9, Some("Absurd out-of-combat regen on tanks")),
            aug(7001, AugmentRarity::Silver, Tier::S, 54.4, 15.3, Some("Huge early gold-value spike for ADCs")),
            aug(7002, AugmentRarity::Silver, Tier::S, 54.1, 14.7, Some("Immediate waveclear & burst breakpoint")),
            aug(7005, AugmentRarity::Silver, Tier::A, 53.6, 13.1, Some("Reliable HP/Mana sustain in nonstop fights")),
            aug(7003, AugmentRarity::Silver, Tier::A, 53.0, 11.5, Some("Scales multiplicative AD builds")),
            aug(7006, AugmentRarity::Silver, Tier::B, 52.1, 9.8, Some("Clean disengage after diving backline")),
            aug(7004, AugmentRarity::Silver, Tier::B, 51.6, 8.4, Some("Pairs well with Luden's / Malignance mana")),
        ];

        let mut builds = HashMap::new();

        // Ahri (103)
        builds.insert(
            ChampionId(103),
            ChampionBuildTemplate {
                primary_role: Role::Mid,
                win_rate: 52.8,
                pick_rate: 12.4,
                runes: RunePageSetup {
                    name: "diff • Ahri Electrocute".into(),
                    primary_style_id: 8100,
                    sub_style_id: 8200,
                    selected_perk_ids: ids(&[8112, 8126, 8138, 8106, 8226, 8210, 5008, 5008, 5001]),
                },
                spells: [SummonerSpellId(4), SummonerSpellId(14)],
                skill_order: skill_order(SkillKey::Q, SkillKey::W, SkillKey::E),
                items: ItemBuildPath {
                    starter: item_ids(&[1056]),
                    boots: item_ids(&[3020, 3158]),
                    core: item_ids(&[3118, 4645, 3089]),
                    situational: item_ids(&[3157, 3135, 6655]),
                },
                matchups: vec![
                    matchup(517, 54.2, 2.1, 3_420),
                    matchup(157, 53.1, 1.4, 4_110),
                    matchup(61, 48.6, -2.3, 2_890),
                    matchup(238, 49.1, -1.7, 3_650),
                ],
                augments: vec![
                    aug(9001, AugmentRarity::Prismatic, Tier::SPlus, 60.4, 15.1, Some("Q return true damage + W/R bolts can crit")),
                    aug(9005, AugmentRarity::Prismatic, Tier::S, 58.2, 11.3, Some("Sub-2s Charm & constant Spirit Rush uptime")),
                    aug(8001, AugmentRarity::Gold, Tier::SPlus, 57.1, 16.0, Some("Non-stop Charm picks across the lane")),
                    aug(8006, AugmentRarity::Gold, Tier::S, 56.2, 12.4, Some("Resets Q/E on every Spirit Rush assist")),
                    aug(7002, AugmentRarity::Silver, Tier::S, 54.8, 14.9, Some("Clean early waveclear breakpoint")),
                    aug(7006, AugmentRarity::Silver, Tier::A, 53.9, 10.5, Some("Triggers on every Spirit Rush charge")),
                ],
            },
        );

        // Aatrox (266)
        builds.insert(
            ChampionId(266),
            ChampionBuildTemplate {
                primary_role: Role::Top,
                win_rate: 52.1,
                pick_rate: 10.8,
                runes: RunePageSetup {
                    name: "diff • Aatrox Conqueror".into(),
                    primary_style_id: 8000,
                    sub_style_id: 8400,
                    selected_perk_ids: ids(&[8010, 9111, 9105, 8299, 8473, 8451, 5008, 5008, 5001]),
                },
                spells: [SummonerSpellId(4), SummonerSpellId(12)],
                skill_order: skill_order(SkillKey::Q, SkillKey::E, SkillKey::W),
                items: ItemBuildPath {
                    starter: item_ids(&[1055]),
                    boots: item_ids(&[3047, 3111]),
                    core: item_ids(&[6692, 6610, 3053]),
                    situational: item_ids(&[6333, 3071, 6694]),
                },
                matchups: vec![
                    matchup(122, 51.8, 0.9, 5_120),
                    matchup(157, 54.4, 2.7, 2_310),
                    matchup(517, 48.2, -2.5, 1_940),
                ],
                augments: vec![
                    aug(9004, AugmentRarity::Prismatic, Tier::SPlus, 59.3, 14.6, Some("Massive R healing + enlarged Q sweetspots")),
                    aug(9002, AugmentRarity::Prismatic, Tier::S, 57.1, 10.2, Some("Passive weaving resets E dash mid-combo")),
                    aug(8003, AugmentRarity::Gold, Tier::SPlus, 56.8, 15.2, Some("Triggers on every Q1/Q2/Q3 cast")),
                    aug(8001, AugmentRarity::Gold, Tier::S, 55.4, 12.9, Some("Perma-Q chain in extended teamfights")),
                    aug(7003, AugmentRarity::Silver, Tier::S, 54.9, 13.8, Some("Multiplies World Ender bonus AD")),
                    aug(7005, AugmentRarity::Silver, Tier::A, 53.7, 11.4, Some("Unkillable drain-tank frontline")),
                ],
            },
        );

        // Jinx (222)
        builds.insert(
            ChampionId(222),
            ChampionBuildTemplate {
                primary_role: Role::Adc,
                win_rate: 52.6,
                pick_rate: 15.2,
                runes: RunePageSetup {
                    name: "diff • Jinx Lethal Tempo".into(),
                    primary_style_id: 8000,
                    sub_style_id: 8200,
                    selected_perk_ids: ids(&[8008, 9111, 9104, 8014, 8226, 8210, 5005, 5008, 5001]),
                },
                spells: [SummonerSpellId(4), SummonerSpellId(21)],
                skill_order: skill_order(SkillKey::Q, SkillKey::W, SkillKey::E),
                items: ItemBuildPath {
                    starter: item_ids(&[1055]),
                    boots: item_ids(&[3006]),
                    core: item_ids(&[6672, 3085, 3031]),
                    situational: item_ids(&[3036, 3072]),
                },
                matchups: vec![
                    matchup(145, 53.4, 1.9, 6_840),
                    matchup(81, 52.9, 1.5, 5_920),
                    matchup(51, 48.1, -2.8, 5_310),
                ],
                augments: vec![
                    aug(9003, AugmentRarity::Prismatic, Tier::SPlus, 61.2, 16.4, Some("Stacks with Get Excited! for 5.0+ AS")),
                    aug(9001, AugmentRarity::Prismatic, Tier::S, 57.5, 10.8, Some("Zap & Super Mega Death Rocket crit")),
                    aug(8002, AugmentRarity::Gold, Tier::SPlus, 58.6, 17.2, Some("Fishbones rockets outrange turrets")),
                    aug(8006, AugmentRarity::Gold, Tier::S, 56.4, 12.6, Some("Double-dip execution resets with passive")),
                    aug(7001, AugmentRarity::Silver, Tier::SPlus, 55.9, 16.8, Some("Instant 1-item spike at level 3")),
                    aug(7003, AugmentRarity::Silver, Tier::A, 53.8, 12.0, Some("Boosts AoE rocket crits")),
                ],
            },
        );

        // Thresh (412)
        builds.insert(
            ChampionId(412),
            ChampionBuildTemplate {
                primary_role: Role::Support,
                win_rate: 51.4,
                pick_rate: 13.1,
                runes: RunePageSetup {
                    name: "diff • Thresh Aftershock".into(),
                    primary_style_id: 8400,
                    sub_style_id: 8200,
                    selected_perk_ids: ids(&[8439, 8446, 8473, 8451, 8226, 8210, 5007, 5011, 5001]),
                },
                spells: [SummonerSpellId(4), SummonerSpellId(14)],
                skill_order: skill_order(SkillKey::Q, SkillKey::W, SkillKey::E),
                items: ItemBuildPath {
                    starter: item_ids(&[3865]),
                    boots: item_ids(&[3009, 3158]),
                    core: item_ids(&[3190, 3109, 3050]),
                    situational: item_ids(&[3111, 3047]),
                },
                matchups: vec![
                    matchup(99, 53.8, 2.4, 4_210),
                    matchup(111, 49.2, -1.6, 4_890),
                ],
                augments: vec![
                    aug(9004, AugmentRarity::Prismatic, Tier::S, 55.9, 13.1, Some("Huge frontline presence with Soul armor")),
                    aug(8001, AugmentRarity::Gold, Tier::SPlus, 56.8, 15.9, Some("Near-zero cooldown Death Sentence chains")),
                    aug(8005, AugmentRarity::Gold, Tier::A, 53.9, 10.4, Some("Stay healthy between hook engages")),
                    aug(7005, AugmentRarity::Silver, Tier::A, 53.1, 11.8, Some("Sustain for constant skirmishing")),
                ],
            },
        );

        // Viego (234)
        builds.insert(
            ChampionId(234),
            ChampionBuildTemplate {
                primary_role: Role::Jungle,
                win_rate: 51.7,
                pick_rate: 11.9,
                runes: RunePageSetup {
                    name: "diff • Viego Conqueror".into(),
                    primary_style_id: 8000,
                    sub_style_id: 8100,
                    selected_perk_ids: ids(&[8010, 9111, 9104, 8014, 8126, 8138, 5005, 5008, 5001]),
                },
                spells: [SummonerSpellId(4), SummonerSpellId(11)],
                skill_order: skill_order(SkillKey::Q, SkillKey::W, SkillKey::E),
                items: ItemBuildPath {
                    starter: item_ids(&[1101]),
                    boots: item_ids(&[3047, 3111]),
                    core: item_ids(&[6672, 6610, 3053]),
                    situational: item_ids(&[6333, 3071, 3036]),
                },
                matchups: vec![
                    matchup(64, 52.3, 1.2, 4_540),
                    matchup(254, 48.9, -1.8, 3_120),
                ],
                augments: vec![
                    aug(9006, AugmentRarity::Prismatic, Tier::SPlus, 58.4, 13.7, Some("Applies double-strike Q on-hit per dash")),
                    aug(9002, AugmentRarity::Prismatic, Tier::S, 57.0, 12.1, Some("Instant W stun loops")),
                    aug(8006, AugmentRarity::Gold, Tier::SPlus, 56.9, 14.5, Some("Amplifies possession chain resets")),
                    aug(7001, AugmentRarity::Silver, Tier::A, 53.8, 12.4, Some("Faster double-hit bursts")),
                ],
            },
        );

        // Zed (238)
        builds.insert(
            ChampionId(238),
            ChampionBuildTemplate {
                primary_role: Role::Mid,
                win_rate: 49.4,
                pick_rate: 9.5,
                runes: RunePageSetup {
                    name: "diff • Zed Electrocute".into(),
                    primary_style_id: 8100,
                    sub_style_id: 8200,
                    selected_perk_ids: ids(&[8112, 8126, 8138, 8106, 8210, 8237, 5008, 5008, 5001]),
                },
                spells: [SummonerSpellId(4), SummonerSpellId(14)],
                skill_order: skill_order(SkillKey::Q, SkillKey::E, SkillKey::W),
                items: ItemBuildPath {
                    starter: item_ids(&[1055]),
                    boots: item_ids(&[3158]),
                    core: item_ids(&[6697, 3142, 6694]),
                    situational: item_ids(&[6692, 6333]),
                },
                matchups: vec![
                    matchup(61, 52.7, 2.2, 3_180),
                    matchup(103, 50.9, 1.1, 3_650),
                    matchup(517, 47.8, -2.6, 2_910),
                ],
                augments: vec![
                    aug(9006, AugmentRarity::Prismatic, Tier::S, 56.1, 12.2, Some("Untargetable follow-up after Death Mark")),
                    aug(8001, AugmentRarity::Gold, Tier::SPlus, 57.4, 15.8, Some("URF-like shadow spam with 60 Haste")),
                    aug(8006, AugmentRarity::Gold, Tier::S, 55.6, 13.0, Some("Guaranteed Death Mark pop + W reset")),
                    aug(7006, AugmentRarity::Silver, Tier::A, 53.5, 11.2, Some("Speed boost on every W/R swap")),
                ],
            },
        );

        Self {
            ranked_entries,
            aram_entries,
            mayhem_entries,
            builds,
            global_augments,
        }
    }
}

impl Default for LocalJsonMetaProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl MetaDataProvider for LocalJsonMetaProvider {
    async fn get_tier_list(
        &self,
        filter: &TierListFilter,
    ) -> Result<Vec<TierListEntry>, CoreError> {
        let base = match filter.mode {
            GameMode::RankedSolo | GameMode::Normal => &self.ranked_entries,
            GameMode::Aram => &self.aram_entries,
            GameMode::AramMayhem | GameMode::Arena => &self.mayhem_entries,
        };

        let mut list: Vec<TierListEntry> = base
            .iter()
            .filter(|e| match filter.role {
                Some(role) if matches!(filter.mode, GameMode::RankedSolo | GameMode::Normal) => {
                    e.role == Some(role)
                }
                _ => true,
            })
            .cloned()
            .collect();

        list.sort_by(|a, b| {
            a.tier
                .cmp(&b.tier)
                .then_with(|| b.win_rate.total_cmp(&a.win_rate))
        });

        Ok(list)
    }

    async fn get_champion_build(
        &self,
        champion_id: ChampionId,
        mode: GameMode,
        role: Option<Role>,
        patch: &str,
    ) -> Result<ChampionBuild, CoreError> {
        if let Some(tpl) = self.builds.get(&champion_id) {
            let mut spells = tpl.spells;
            if matches!(mode, GameMode::Aram | GameMode::AramMayhem) {
                spells = [SummonerSpellId(4), SummonerSpellId(32)];
            }
            let effective_role = match mode {
                GameMode::Aram | GameMode::AramMayhem | GameMode::Arena => None,
                _ => role.or(Some(tpl.primary_role)),
            };

            return Ok(ChampionBuild {
                champion_id,
                mode,
                role: effective_role,
                patch: patch.to_string(),
                win_rate: tpl.win_rate,
                pick_rate: tpl.pick_rate,
                runes: tpl.runes.clone(),
                summoner_spells: spells,
                skill_order: tpl.skill_order.clone(),
                items: tpl.items.clone(),
                matchups: tpl.matchups.clone(),
                augments: tpl.augments.clone(),
            });
        }

        // Graceful synthesized build for any of the 160+ DDragon champions not yet hand-authored
        let is_aram = matches!(mode, GameMode::Aram | GameMode::AramMayhem);
        Ok(ChampionBuild {
            champion_id,
            mode,
            role: if is_aram { None } else { role.or(Some(Role::Mid)) },
            patch: patch.to_string(),
            win_rate: 50.8,
            pick_rate: 6.4,
            runes: RunePageSetup {
                name: format!("diff • Standard #{}", champion_id.0),
                primary_style_id: 8000,
                sub_style_id: 8200,
                selected_perk_ids: ids(&[8010, 9111, 9105, 8014, 8226, 8210, 5008, 5008, 5001]),
            },
            summoner_spells: if is_aram {
                [SummonerSpellId(4), SummonerSpellId(32)]
            } else {
                [SummonerSpellId(4), SummonerSpellId(14)]
            },
            skill_order: skill_order(SkillKey::Q, SkillKey::W, SkillKey::E),
            items: ItemBuildPath {
                starter: item_ids(&[1056]),
                boots: item_ids(&[3020, 3158]),
                core: item_ids(&[6655, 4645, 3089]),
                situational: item_ids(&[3157, 3135]),
            },
            matchups: vec![
                matchup(103, 50.9, 0.8, 1_840),
                matchup(266, 49.4, -0.9, 1_520),
            ],
            augments: self.global_augments.iter().take(6).cloned().collect(),
        })
    }

    async fn get_augment_tier_list(
        &self,
        champion_id: Option<ChampionId>,
    ) -> Result<Vec<AugmentRecommendation>, CoreError> {
        if let Some(id) = champion_id {
            if let Some(tpl) = self.builds.get(&id) {
                return Ok(tpl.augments.clone());
            }
        }
        Ok(self.global_augments.clone())
    }
}

fn entry(
    champion_id: u32,
    role: Option<Role>,
    tier: Tier,
    win_rate: f32,
    pick_rate: f32,
    ban_rate: f32,
    matches: u32,
) -> TierListEntry {
    TierListEntry {
        champion_id: ChampionId(champion_id),
        role,
        tier,
        win_rate,
        pick_rate,
        ban_rate,
        matches,
    }
}

fn aug(
    id: u32,
    rarity: AugmentRarity,
    tier: Tier,
    win_rate: f32,
    pick_rate: f32,
    note: Option<&str>,
) -> AugmentRecommendation {
    AugmentRecommendation {
        augment_id: AugmentId(id),
        rarity,
        tier,
        win_rate,
        pick_rate,
        delta_pp: ((win_rate - 50.0) * 10.0).round() / 10.0,
        rarity_rank: 0,
        rarity_total: 0,
        games: 0,
        verdict: None,
        synergy_note: note.map(str::to_string),
    }
}

fn matchup(opponent: u32, win_rate: f32, delta: f32, matches: u32) -> MatchupEntry {
    MatchupEntry {
        opponent_id: ChampionId(opponent),
        win_rate,
        delta,
        matches,
    }
}

fn ids(raw: &[u32]) -> Vec<RuneId> {
    raw.iter().copied().map(RuneId).collect()
}

fn item_ids(raw: &[u32]) -> Vec<ItemId> {
    raw.iter().copied().map(ItemId).collect()
}

fn skill_order(first: SkillKey, second: SkillKey, third: SkillKey) -> Vec<SkillKey> {
    vec![
        first,
        second,
        third,
        first,
        first,
        SkillKey::R,
        first,
        second,
        first,
        second,
        SkillKey::R,
        second,
        second,
        third,
        third,
        SkillKey::R,
        third,
        third,
    ]
}
