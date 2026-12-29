use std::collections::HashMap;
use std::path::PathBuf;

use async_trait::async_trait;
use diff_types::{
    AugmentId, AugmentRarity, AugmentRecommendation, BuildAnalytics, ChampionBuild, ChampionId,
    GameMode, ItemBuildPath, ItemId, ItemSetStat, ItemSlotStat, ItemStack, MatchupEntry,
    MetaSnapshot, Role, RuneId, RunePageSetup, SkillKey, SpellPairStat, SummonerSpellId, Tier,
    TierListEntry, TierListFilter, build_key,
};
use tracing::{info, warn};

use crate::{CoreError, MetaDataProvider, config::app_data_dir};

pub struct LocalJsonMetaProvider {
    snapshot: Option<MetaSnapshot>,
    ranked_entries: Vec<TierListEntry>,
    aram_entries: Vec<TierListEntry>,
    mayhem_entries: Vec<TierListEntry>,
    builds: HashMap<ChampionId, ChampionBuildTemplate>,
    global_augments: Vec<AugmentRecommendation>,
}

fn load_meta_dataset() -> Option<MetaSnapshot> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(explicit) = std::env::var("DIFF_META_DATASET")
        && !explicit.trim().is_empty()
    {
        candidates.push(PathBuf::from(explicit));
    }
    if let Ok(cwd) = std::env::current_dir() {
        let mut dir = Some(cwd.as_path());
        for _ in 0..4 {
            if let Some(d) = dir {
                candidates.push(d.join("meta-dataset.json"));
                dir = d.parent();
            }
        }
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        candidates.push(parent.join("meta-dataset.json"));
    }
    candidates.push(app_data_dir().join("meta-dataset.json"));

    for path in candidates {
        if path.is_file() {
            match std::fs::read_to_string(&path) {
                Ok(raw) => match serde_json::from_str::<MetaSnapshot>(&raw) {
                    Ok(snap) if !snap.builds.is_empty() || !snap.tier_lists.is_empty() => {
                        info!(
                            path = %path.display(),
                            patch = %snap.patch,
                            matches = snap.total_matches,
                            builds = snap.builds.len(),
                            "Loaded real Riot Match-V5 meta-dataset.json"
                        );
                        return Some(snap);
                    }
                    Ok(_) => {}
                    Err(err) => {
                        warn!(path = %path.display(), error = %err, "Failed to parse meta-dataset.json");
                    }
                },
                Err(err) => {
                    warn!(path = %path.display(), error = %err, "Failed to read meta-dataset.json");
                }
            }
        }
    }
    None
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
            aug(
                9001,
                AugmentRarity::Prismatic,
                Tier::SPlus,
                58.9,
                14.2,
                Some("Massive burst spike with AP crit scaling"),
            ),
            aug(
                9003,
                AugmentRarity::Prismatic,
                Tier::SPlus,
                58.1,
                12.8,
                Some("Infinite kiting & Attack Speed ramp for Marksmen"),
            ),
            aug(
                9002,
                AugmentRarity::Prismatic,
                Tier::S,
                56.7,
                11.4,
                Some("Near-permanent basic ability uptime on fighters"),
            ),
            aug(
                9005,
                AugmentRarity::Prismatic,
                Tier::S,
                56.3,
                10.9,
                Some("Converts Rabadon AP into 100+ Ability Haste"),
            ),
            aug(
                9004,
                AugmentRarity::Prismatic,
                Tier::A,
                54.8,
                9.7,
                Some("Dominant frontline scaling with HP items"),
            ),
            aug(
                9006,
                AugmentRarity::Prismatic,
                Tier::A,
                54.1,
                8.6,
                Some("Untargetable backline access + on-hit procs"),
            ),
            aug(
                8001,
                AugmentRarity::Gold,
                Tier::SPlus,
                56.4,
                16.5,
                Some("Universal tempo boost for every caster"),
            ),
            aug(
                8006,
                AugmentRarity::Gold,
                Tier::S,
                55.7,
                13.4,
                Some("Chain resets in chaotic ARAM Mayhem fights"),
            ),
            aug(
                8002,
                AugmentRarity::Gold,
                Tier::S,
                55.2,
                12.1,
                Some("Safe DPS spacing outranging enemy mages"),
            ),
            aug(
                8004,
                AugmentRarity::Gold,
                Tier::A,
                54.0,
                11.8,
                Some("Free 150+ AP by mid-game in constant 5v5s"),
            ),
            aug(
                8003,
                AugmentRarity::Gold,
                Tier::A,
                53.5,
                10.2,
                Some("Sustains through poke on low-CD skirmishers"),
            ),
            aug(
                8005,
                AugmentRarity::Gold,
                Tier::B,
                52.3,
                8.9,
                Some("Absurd out-of-combat regen on tanks"),
            ),
            aug(
                7001,
                AugmentRarity::Silver,
                Tier::S,
                54.4,
                15.3,
                Some("Huge early gold-value spike for ADCs"),
            ),
            aug(
                7002,
                AugmentRarity::Silver,
                Tier::S,
                54.1,
                14.7,
                Some("Immediate waveclear & burst breakpoint"),
            ),
            aug(
                7005,
                AugmentRarity::Silver,
                Tier::A,
                53.6,
                13.1,
                Some("Reliable HP/Mana sustain in nonstop fights"),
            ),
            aug(
                7003,
                AugmentRarity::Silver,
                Tier::A,
                53.0,
                11.5,
                Some("Scales multiplicative AD builds"),
            ),
            aug(
                7006,
                AugmentRarity::Silver,
                Tier::B,
                52.1,
                9.8,
                Some("Clean disengage after diving backline"),
            ),
            aug(
                7004,
                AugmentRarity::Silver,
                Tier::B,
                51.6,
                8.4,
                Some("Pairs well with Luden's / Malignance mana"),
            ),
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
                    aug(
                        9001,
                        AugmentRarity::Prismatic,
                        Tier::SPlus,
                        60.4,
                        15.1,
                        Some("Q return true damage + W/R bolts can crit"),
                    ),
                    aug(
                        9005,
                        AugmentRarity::Prismatic,
                        Tier::S,
                        58.2,
                        11.3,
                        Some("Sub-2s Charm & constant Spirit Rush uptime"),
                    ),
                    aug(
                        8001,
                        AugmentRarity::Gold,
                        Tier::SPlus,
                        57.1,
                        16.0,
                        Some("Non-stop Charm picks across the lane"),
                    ),
                    aug(
                        8006,
                        AugmentRarity::Gold,
                        Tier::S,
                        56.2,
                        12.4,
                        Some("Resets Q/E on every Spirit Rush assist"),
                    ),
                    aug(
                        7002,
                        AugmentRarity::Silver,
                        Tier::S,
                        54.8,
                        14.9,
                        Some("Clean early waveclear breakpoint"),
                    ),
                    aug(
                        7006,
                        AugmentRarity::Silver,
                        Tier::A,
                        53.9,
                        10.5,
                        Some("Triggers on every Spirit Rush charge"),
                    ),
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
                    aug(
                        9004,
                        AugmentRarity::Prismatic,
                        Tier::SPlus,
                        59.3,
                        14.6,
                        Some("Massive R healing + enlarged Q sweetspots"),
                    ),
                    aug(
                        9002,
                        AugmentRarity::Prismatic,
                        Tier::S,
                        57.1,
                        10.2,
                        Some("Passive weaving resets E dash mid-combo"),
                    ),
                    aug(
                        8003,
                        AugmentRarity::Gold,
                        Tier::SPlus,
                        56.8,
                        15.2,
                        Some("Triggers on every Q1/Q2/Q3 cast"),
                    ),
                    aug(
                        8001,
                        AugmentRarity::Gold,
                        Tier::S,
                        55.4,
                        12.9,
                        Some("Perma-Q chain in extended teamfights"),
                    ),
                    aug(
                        7003,
                        AugmentRarity::Silver,
                        Tier::S,
                        54.9,
                        13.8,
                        Some("Multiplies World Ender bonus AD"),
                    ),
                    aug(
                        7005,
                        AugmentRarity::Silver,
                        Tier::A,
                        53.7,
                        11.4,
                        Some("Unkillable drain-tank frontline"),
                    ),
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
                    aug(
                        9003,
                        AugmentRarity::Prismatic,
                        Tier::SPlus,
                        61.2,
                        16.4,
                        Some("Stacks with Get Excited! for 5.0+ AS"),
                    ),
                    aug(
                        9001,
                        AugmentRarity::Prismatic,
                        Tier::S,
                        57.5,
                        10.8,
                        Some("Zap & Super Mega Death Rocket crit"),
                    ),
                    aug(
                        8002,
                        AugmentRarity::Gold,
                        Tier::SPlus,
                        58.6,
                        17.2,
                        Some("Fishbones rockets outrange turrets"),
                    ),
                    aug(
                        8006,
                        AugmentRarity::Gold,
                        Tier::S,
                        56.4,
                        12.6,
                        Some("Double-dip execution resets with passive"),
                    ),
                    aug(
                        7001,
                        AugmentRarity::Silver,
                        Tier::SPlus,
                        55.9,
                        16.8,
                        Some("Instant 1-item spike at level 3"),
                    ),
                    aug(
                        7003,
                        AugmentRarity::Silver,
                        Tier::A,
                        53.8,
                        12.0,
                        Some("Boosts AoE rocket crits"),
                    ),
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
                    aug(
                        9004,
                        AugmentRarity::Prismatic,
                        Tier::S,
                        55.9,
                        13.1,
                        Some("Huge frontline presence with Soul armor"),
                    ),
                    aug(
                        8001,
                        AugmentRarity::Gold,
                        Tier::SPlus,
                        56.8,
                        15.9,
                        Some("Near-zero cooldown Death Sentence chains"),
                    ),
                    aug(
                        8005,
                        AugmentRarity::Gold,
                        Tier::A,
                        53.9,
                        10.4,
                        Some("Stay healthy between hook engages"),
                    ),
                    aug(
                        7005,
                        AugmentRarity::Silver,
                        Tier::A,
                        53.1,
                        11.8,
                        Some("Sustain for constant skirmishing"),
                    ),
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
                    aug(
                        9006,
                        AugmentRarity::Prismatic,
                        Tier::SPlus,
                        58.4,
                        13.7,
                        Some("Applies double-strike Q on-hit per dash"),
                    ),
                    aug(
                        9002,
                        AugmentRarity::Prismatic,
                        Tier::S,
                        57.0,
                        12.1,
                        Some("Instant W stun loops"),
                    ),
                    aug(
                        8006,
                        AugmentRarity::Gold,
                        Tier::SPlus,
                        56.9,
                        14.5,
                        Some("Amplifies possession chain resets"),
                    ),
                    aug(
                        7001,
                        AugmentRarity::Silver,
                        Tier::A,
                        53.8,
                        12.4,
                        Some("Faster double-hit bursts"),
                    ),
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
                    aug(
                        9006,
                        AugmentRarity::Prismatic,
                        Tier::S,
                        56.1,
                        12.2,
                        Some("Untargetable follow-up after Death Mark"),
                    ),
                    aug(
                        8001,
                        AugmentRarity::Gold,
                        Tier::SPlus,
                        57.4,
                        15.8,
                        Some("URF-like shadow spam with 60 Haste"),
                    ),
                    aug(
                        8006,
                        AugmentRarity::Gold,
                        Tier::S,
                        55.6,
                        13.0,
                        Some("Guaranteed Death Mark pop + W reset"),
                    ),
                    aug(
                        7006,
                        AugmentRarity::Silver,
                        Tier::A,
                        53.5,
                        11.2,
                        Some("Speed boost on every W/R swap"),
                    ),
                ],
            },
        );

        let snapshot = load_meta_dataset();

        Self {
            snapshot,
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
        if let Some(ref snap) = self.snapshot
            && let Some(entries) = snap.tier_lists.get(&filter.mode)
            && !entries.is_empty()
        {
            let filtered: Vec<TierListEntry> = entries
                .iter()
                .filter(|e| match filter.role {
                    Some(role)
                        if matches!(filter.mode, GameMode::RankedSolo | GameMode::Normal) =>
                    {
                        e.role == Some(role)
                    }
                    _ => true,
                })
                .cloned()
                .collect();
            return Ok(filtered);
        }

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
        // 1. Prefer real Riot Match-V5 aggregated data from `meta-dataset.json`
        if let Some(ref snap) = self.snapshot {
            if let Some(build) = snap.builds.get(&build_key(mode, champion_id, role)) {
                return Ok(build.clone());
            }
            // If exact role wasn't found (or role is None), pick the highest-sample real build for this champion & mode
            if let Some(best) = snap
                .builds
                .values()
                .filter(|b| b.mode == mode && b.champion_id == champion_id)
                .max_by_key(|b| b.analytics.total_games)
            {
                return Ok(best.clone());
            }
        }

        if let Some(tpl) = self.builds.get(&champion_id) {
            let mut spells = tpl.spells;
            if matches!(mode, GameMode::Aram | GameMode::AramMayhem) {
                spells = [SummonerSpellId(4), SummonerSpellId(32)];
            }
            let effective_role = match mode {
                GameMode::Aram | GameMode::AramMayhem | GameMode::Arena => None,
                _ => role.or(Some(tpl.primary_role)),
            };

            let total_games = self
                .ranked_entries
                .iter()
                .find(|e| e.champion_id == champion_id)
                .map(|e| e.matches)
                .unwrap_or(28_400);
            let analytics = synthesize_build_analytics(
                champion_id,
                mode,
                effective_role,
                tpl.win_rate,
                total_games,
                spells,
                &tpl.items,
            );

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
                analytics,
            });
        }

        // Graceful synthesized build for any of the 160+ DDragon champions not yet hand-authored
        let is_aram = matches!(mode, GameMode::Aram | GameMode::AramMayhem);
        let effective_role = if is_aram {
            None
        } else {
            role.or(Some(Role::Mid))
        };
        let spells = if is_aram {
            [SummonerSpellId(4), SummonerSpellId(32)]
        } else {
            [SummonerSpellId(4), SummonerSpellId(14)]
        };
        let items = ItemBuildPath {
            starter: item_ids(&[1056]),
            boots: item_ids(&[3020, 3158]),
            core: item_ids(&[6655, 4645, 3089]),
            situational: item_ids(&[3157, 3135]),
        };
        let analytics = synthesize_build_analytics(
            champion_id,
            mode,
            effective_role,
            50.8,
            18_600,
            spells,
            &items,
        );
        Ok(ChampionBuild {
            champion_id,
            mode,
            role: effective_role,
            patch: patch.to_string(),
            win_rate: 50.8,
            pick_rate: 6.4,
            runes: RunePageSetup {
                name: format!("diff • Standard #{}", champion_id.0),
                primary_style_id: 8000,
                sub_style_id: 8200,
                selected_perk_ids: ids(&[8010, 9111, 9105, 8014, 8226, 8210, 5008, 5008, 5001]),
            },
            summoner_spells: spells,
            skill_order: skill_order(SkillKey::Q, SkillKey::W, SkillKey::E),
            items,
            matchups: vec![
                matchup(103, 50.9, 0.8, 1_840),
                matchup(266, 49.4, -0.9, 1_520),
            ],
            augments: self.global_augments.iter().take(6).cloned().collect(),
            analytics,
        })
    }

    async fn get_augment_tier_list(
        &self,
        champion_id: Option<ChampionId>,
    ) -> Result<Vec<AugmentRecommendation>, CoreError> {
        if let Some(id) = champion_id
            && let Some(tpl) = self.builds.get(&id)
        {
            return Ok(tpl.augments.clone());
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
        counters: Vec::new(),
        trend: 0,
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
        score: crate::augments::score_from_win_rate(win_rate),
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

fn round1(v: f32) -> f32 {
    (v * 10.0).round() / 10.0
}

fn stack(id: u32, count: u8) -> ItemStack {
    ItemStack {
        item_id: ItemId(id),
        count,
    }
}

fn slot_stat(
    item_id: Option<u32>,
    win_rate: f32,
    pick_rate: f32,
    total_games: u32,
    avg_time_min: Option<u8>,
) -> ItemSlotStat {
    ItemSlotStat {
        item_id: item_id.map(ItemId),
        win_rate: round1(win_rate),
        pick_rate: round1(pick_rate),
        games: ((total_games as f32 * (pick_rate / 100.0)).round() as u32).max(12),
        avg_time_min,
    }
}

pub(crate) fn synthesize_build_analytics(
    _champion_id: ChampionId,
    mode: GameMode,
    role: Option<Role>,
    base_wr: f32,
    total_games: u32,
    primary_spells: [SummonerSpellId; 2],
    items: &ItemBuildPath,
) -> BuildAnalytics {
    let is_aram = matches!(mode, GameMode::Aram | GameMode::AramMayhem);
    let primary_starter = items.starter.first().map(|i| i.0).unwrap_or(1056);
    let is_ap = primary_starter == 1056;
    let is_support = primary_starter == 3865 || role == Some(Role::Support);
    let is_jungle = primary_starter == 1101 || role == Some(Role::Jungle);
    let is_adc = role == Some(Role::Adc);

    // 1. Summoner Spell Pairs
    let alt_spells: Vec<([u32; 2], f32, f32)> = if is_aram {
        vec![
            (
                [primary_spells[0].0, primary_spells[1].0],
                base_wr + 0.6,
                68.4,
            ),
            ([4, 6], base_wr + 0.2, 14.2),
            ([4, 3], base_wr - 0.5, 9.1),
            ([4, 13], base_wr - 1.4, 5.4),
            ([4, 21], base_wr - 0.8, 2.9),
        ]
    } else if is_jungle {
        vec![
            (
                [primary_spells[0].0, primary_spells[1].0],
                base_wr + 0.3,
                91.2,
            ),
            ([6, 11], base_wr + 0.8, 6.4),
            ([14, 11], base_wr - 1.1, 1.8),
            ([3, 11], base_wr - 1.9, 0.6),
        ]
    } else if is_adc {
        vec![
            (
                [primary_spells[0].0, primary_spells[1].0],
                base_wr + 0.4,
                64.8,
            ),
            ([4, 7], base_wr - 0.6, 19.3),
            ([4, 1], base_wr + 0.9, 9.7),
            ([4, 6], base_wr + 0.1, 4.4),
            ([4, 3], base_wr - 1.2, 1.8),
        ]
    } else if role == Some(Role::Top) {
        vec![
            (
                [primary_spells[0].0, primary_spells[1].0],
                base_wr + 0.3,
                76.5,
            ),
            ([4, 14], base_wr - 0.4, 15.8),
            ([4, 6], base_wr + 0.7, 5.1),
            ([6, 12], base_wr - 0.9, 2.6),
        ]
    } else if is_support {
        vec![
            (
                [primary_spells[0].0, primary_spells[1].0],
                base_wr + 0.4,
                71.2,
            ),
            ([4, 3], base_wr - 0.3, 21.6),
            ([4, 7], base_wr - 1.1, 5.4),
            ([4, 21], base_wr - 2.0, 1.8),
        ]
    } else {
        vec![
            (
                [primary_spells[0].0, primary_spells[1].0],
                base_wr + 0.4,
                68.7,
            ),
            ([4, 12], base_wr - 0.2, 22.4),
            ([4, 21], base_wr + 0.6, 4.8),
            ([4, 1], base_wr - 0.7, 2.5),
            ([4, 6], base_wr + 0.1, 1.6),
        ]
    };

    let mut seen_pairs: Vec<[u32; 2]> = Vec::new();
    let summoner_spells: Vec<SpellPairStat> = alt_spells
        .into_iter()
        .filter(|([s1, s2], _, _)| {
            let mut key = [*s1, *s2];
            key.sort_unstable();
            if seen_pairs.contains(&key) {
                false
            } else {
                seen_pairs.push(key);
                true
            }
        })
        .map(|([s1, s2], wr, pr)| SpellPairStat {
            spells: [SummonerSpellId(s1), SummonerSpellId(s2)],
            win_rate: round1(wr),
            pick_rate: round1(pr),
            games: ((total_games as f32 * (pr / 100.0)).round() as u32).max(18),
        })
        .collect();

    // 2. Starting Item Sets
    let starting_sets: Vec<ItemSetStat> = if is_jungle {
        vec![
            ItemSetStat {
                items: vec![stack(1101, 1), stack(2003, 1)],
                win_rate: round1(base_wr + 0.3),
                pick_rate: 54.2,
                games: (total_games as f32 * 0.542) as u32,
                with_boots: false,
            },
            ItemSetStat {
                items: vec![stack(1102, 1), stack(2003, 1)],
                win_rate: round1(base_wr + 0.6),
                pick_rate: 28.6,
                games: (total_games as f32 * 0.286) as u32,
                with_boots: false,
            },
            ItemSetStat {
                items: vec![stack(1103, 1), stack(2003, 1)],
                win_rate: round1(base_wr - 0.4),
                pick_rate: 12.1,
                games: (total_games as f32 * 0.121) as u32,
                with_boots: false,
            },
            ItemSetStat {
                items: vec![stack(1101, 1)],
                win_rate: round1(base_wr + 1.1),
                pick_rate: 5.1,
                games: (total_games as f32 * 0.051) as u32,
                with_boots: false,
            },
        ]
    } else if is_support {
        vec![
            ItemSetStat {
                items: vec![stack(3865, 1), stack(2003, 2)],
                win_rate: round1(base_wr + 0.2),
                pick_rate: 88.4,
                games: (total_games as f32 * 0.884) as u32,
                with_boots: false,
            },
            ItemSetStat {
                items: vec![stack(3865, 1), stack(2003, 1)],
                win_rate: round1(base_wr - 0.5),
                pick_rate: 7.9,
                games: (total_games as f32 * 0.079) as u32,
                with_boots: false,
            },
            ItemSetStat {
                items: vec![stack(3865, 1)],
                win_rate: round1(base_wr - 1.2),
                pick_rate: 3.7,
                games: (total_games as f32 * 0.037) as u32,
                with_boots: false,
            },
        ]
    } else if is_ap {
        vec![
            ItemSetStat {
                items: vec![stack(1056, 1), stack(2003, 2)],
                win_rate: round1(base_wr + 0.4),
                pick_rate: 69.8,
                games: (total_games as f32 * 0.698) as u32,
                with_boots: false,
            },
            ItemSetStat {
                items: vec![stack(1082, 1), stack(2031, 1)],
                win_rate: round1(base_wr + 1.3),
                pick_rate: 16.4,
                games: (total_games as f32 * 0.164) as u32,
                with_boots: false,
            },
            ItemSetStat {
                items: vec![stack(1054, 1), stack(2003, 1)],
                win_rate: round1(base_wr - 0.8),
                pick_rate: 7.2,
                games: (total_games as f32 * 0.072) as u32,
                with_boots: false,
            },
            ItemSetStat {
                items: vec![stack(3070, 1), stack(2003, 2)],
                win_rate: round1(base_wr - 1.5),
                pick_rate: 4.5,
                games: (total_games as f32 * 0.045) as u32,
                with_boots: false,
            },
            ItemSetStat {
                items: vec![stack(1056, 1)],
                win_rate: round1(base_wr + 0.1),
                pick_rate: 2.1,
                games: (total_games as f32 * 0.021) as u32,
                with_boots: false,
            },
        ]
    } else {
        vec![
            ItemSetStat {
                items: vec![stack(1055, 1), stack(2003, 1)],
                win_rate: round1(base_wr + 0.3),
                pick_rate: 62.5,
                games: (total_games as f32 * 0.625) as u32,
                with_boots: false,
            },
            ItemSetStat {
                items: vec![stack(1054, 1), stack(2003, 1)],
                win_rate: round1(base_wr - 0.4),
                pick_rate: 21.8,
                games: (total_games as f32 * 0.218) as u32,
                with_boots: false,
            },
            ItemSetStat {
                items: vec![stack(1036, 1), stack(2031, 1)],
                win_rate: round1(base_wr + 1.0),
                pick_rate: 9.4,
                games: (total_games as f32 * 0.094) as u32,
                with_boots: false,
            },
            ItemSetStat {
                items: vec![stack(1083, 1), stack(2003, 1)],
                win_rate: round1(base_wr + 0.7),
                pick_rate: 4.3,
                games: (total_games as f32 * 0.043) as u32,
                with_boots: false,
            },
            ItemSetStat {
                items: vec![stack(1036, 1), stack(2003, 3)],
                win_rate: round1(base_wr - 1.1),
                pick_rate: 2.0,
                games: (total_games as f32 * 0.020) as u32,
                with_boots: false,
            },
        ]
    };

    // 3. Early Items (10 min)
    let early_items: Vec<ItemSlotStat> = if is_ap {
        vec![
            slot_stat(Some(3802), base_wr + 0.8, 72.4, total_games, Some(6)),
            slot_stat(Some(1001), base_wr + 0.2, 68.1, total_games, Some(5)),
            slot_stat(Some(1052), base_wr - 0.3, 58.6, total_games, Some(4)),
            slot_stat(Some(1082), base_wr + 2.4, 34.2, total_games, Some(5)),
            slot_stat(Some(1026), base_wr + 1.1, 31.8, total_games, Some(8)),
            slot_stat(Some(2031), base_wr + 0.5, 27.4, total_games, Some(5)),
            slot_stat(Some(2055), base_wr + 1.6, 22.9, total_games, Some(7)),
            slot_stat(Some(3108), base_wr + 0.4, 18.5, total_games, Some(8)),
        ]
    } else if is_support {
        vec![
            slot_stat(Some(1001), base_wr + 0.4, 78.2, total_games, Some(5)),
            slot_stat(Some(2055), base_wr + 1.5, 64.7, total_games, Some(6)),
            slot_stat(Some(3067), base_wr + 0.9, 52.1, total_games, Some(8)),
            slot_stat(Some(1028), base_wr - 0.2, 46.8, total_games, Some(6)),
            slot_stat(Some(1029), base_wr + 0.1, 35.4, total_games, Some(7)),
            slot_stat(Some(2031), base_wr + 0.6, 24.1, total_games, Some(5)),
            slot_stat(Some(3024), base_wr + 1.2, 16.3, total_games, Some(9)),
        ]
    } else if is_adc {
        vec![
            slot_stat(Some(1001), base_wr + 0.2, 74.5, total_games, Some(5)),
            slot_stat(Some(1037), base_wr + 0.6, 61.2, total_games, Some(6)),
            slot_stat(Some(1038), base_wr + 1.8, 44.3, total_games, Some(7)),
            slot_stat(Some(1043), base_wr + 0.5, 38.9, total_games, Some(7)),
            slot_stat(Some(1036), base_wr - 0.5, 52.0, total_games, Some(4)),
            slot_stat(Some(1083), base_wr + 1.2, 23.6, total_games, Some(5)),
            slot_stat(Some(2031), base_wr + 0.4, 19.8, total_games, Some(5)),
            slot_stat(Some(2055), base_wr + 1.3, 14.2, total_games, Some(8)),
        ]
    } else {
        vec![
            slot_stat(Some(1036), base_wr - 0.2, 76.4, total_games, Some(4)),
            slot_stat(Some(1001), base_wr + 0.3, 66.8, total_games, Some(5)),
            slot_stat(Some(3133), base_wr + 0.9, 51.2, total_games, Some(7)),
            slot_stat(Some(1037), base_wr + 0.6, 44.7, total_games, Some(6)),
            slot_stat(Some(3134), base_wr + 1.4, 38.1, total_games, Some(7)),
            slot_stat(Some(2031), base_wr + 0.5, 29.4, total_games, Some(5)),
            slot_stat(Some(2055), base_wr + 1.5, 24.8, total_games, Some(7)),
            slot_stat(Some(1028), base_wr - 0.4, 21.5, total_games, Some(6)),
        ]
    };

    // Extract core / situational / boot IDs with safe fallbacks
    let c0 = items.core.first().map(|i| i.0).unwrap_or(6655);
    let c1 = items.core.get(1).map(|i| i.0).unwrap_or(4645);
    let c2 = items.core.get(2).map(|i| i.0).unwrap_or(3089);
    let s0 = items.situational.first().map(|i| i.0).unwrap_or(3157);
    let s1 = items.situational.get(1).map(|i| i.0).unwrap_or(3135);
    let s2 = items
        .situational
        .get(2)
        .map(|i| i.0)
        .unwrap_or(if is_ap { 3102 } else { 3026 });

    let b0 = items.boots.first().map(|i| i.0).unwrap_or(3020);
    let b1 = items
        .boots
        .get(1)
        .map(|i| i.0)
        .unwrap_or(if is_ap { 3158 } else { 3111 });
    let b2 = if b0 != 3111 && b1 != 3111 {
        3111
    } else if b0 != 3047 && b1 != 3047 {
        3047
    } else {
        3009
    };
    let b3 = if b0 != 3009 && b1 != 3009 && b2 != 3009 {
        3009
    } else {
        3158
    };

    // 4. Boots options (including No Boots)
    let boots = vec![
        slot_stat(Some(b0), base_wr + 0.8, 63.4, total_games, Some(13)),
        slot_stat(Some(b1), base_wr - 0.3, 18.2, total_games, Some(14)),
        slot_stat(Some(b2), base_wr + 0.4, 9.6, total_games, Some(15)),
        slot_stat(Some(b3), base_wr - 0.6, 5.1, total_games, Some(15)),
        slot_stat(Some(1001), base_wr - 14.2, 2.8, total_games, Some(8)),
        slot_stat(None, base_wr - 11.4, 0.9, total_games, None),
    ];

    // 5. Per-slot Item breakdowns (Item 1..5)
    let item_1 = vec![
        slot_stat(Some(c0), base_wr + 1.1, 58.4, total_games, Some(11)),
        slot_stat(Some(c1), base_wr + 0.2, 21.7, total_games, Some(11)),
        slot_stat(Some(s0), base_wr - 0.6, 10.5, total_games, Some(12)),
        slot_stat(Some(s2), base_wr + 0.5, 5.8, total_games, Some(12)),
        slot_stat(Some(c2), base_wr - 1.4, 3.6, total_games, Some(13)),
    ];

    let item_2 = vec![
        slot_stat(Some(c1), base_wr + 1.4, 49.6, total_games, Some(19)),
        slot_stat(Some(c2), base_wr + 2.1, 18.3, total_games, Some(20)),
        slot_stat(Some(s0), base_wr + 0.6, 14.8, total_games, Some(19)),
        slot_stat(Some(c0), base_wr - 0.5, 9.2, total_games, Some(19)),
        slot_stat(Some(s1), base_wr + 0.9, 5.4, total_games, Some(20)),
        slot_stat(Some(s2), base_wr - 0.8, 2.7, total_games, Some(20)),
    ];

    let item_3 = vec![
        slot_stat(Some(c2), base_wr + 3.2, 34.5, total_games, Some(25)),
        slot_stat(Some(s0), base_wr + 2.1, 24.8, total_games, Some(25)),
        slot_stat(Some(s1), base_wr + 2.8, 17.6, total_games, Some(25)),
        slot_stat(Some(c1), base_wr + 1.6, 11.4, total_games, Some(24)),
        slot_stat(Some(s2), base_wr + 1.9, 7.2, total_games, Some(26)),
    ];

    let item_4 = vec![
        slot_stat(Some(s0), base_wr + 4.1, 28.4, total_games, Some(30)),
        slot_stat(Some(s1), base_wr + 4.6, 24.1, total_games, Some(30)),
        slot_stat(Some(c2), base_wr + 5.2, 18.9, total_games, Some(31)),
        slot_stat(Some(s2), base_wr + 3.4, 14.2, total_games, Some(31)),
    ];

    let item_5 = vec![
        slot_stat(Some(s1), base_wr + 5.4, 26.2, total_games, Some(35)),
        slot_stat(Some(s2), base_wr + 4.9, 22.8, total_games, Some(35)),
        slot_stat(Some(s0), base_wr + 4.3, 19.5, total_games, Some(36)),
        slot_stat(Some(c2), base_wr + 6.1, 14.1, total_games, Some(36)),
    ];

    // 6. Core Item Sets (2-item & 3-item, with boots & without boots)
    let core_sets = vec![
        // 3-item with boots
        ItemSetStat {
            items: vec![stack(c0, 1), stack(b0, 1), stack(c1, 1)],
            win_rate: round1(base_wr + 1.8),
            pick_rate: 31.4,
            games: (total_games as f32 * 0.314) as u32,
            with_boots: true,
        },
        ItemSetStat {
            items: vec![stack(c0, 1), stack(b1, 1), stack(c1, 1)],
            win_rate: round1(base_wr + 0.9),
            pick_rate: 11.2,
            games: (total_games as f32 * 0.112) as u32,
            with_boots: true,
        },
        ItemSetStat {
            items: vec![stack(c0, 1), stack(b0, 1), stack(s0, 1)],
            win_rate: round1(base_wr + 1.2),
            pick_rate: 8.6,
            games: (total_games as f32 * 0.086) as u32,
            with_boots: true,
        },
        ItemSetStat {
            items: vec![stack(c1, 1), stack(b0, 1), stack(c2, 1)],
            win_rate: round1(base_wr + 2.4),
            pick_rate: 6.3,
            games: (total_games as f32 * 0.063) as u32,
            with_boots: true,
        },
        ItemSetStat {
            items: vec![stack(c0, 1), stack(b0, 1), stack(c2, 1)],
            win_rate: round1(base_wr + 2.9),
            pick_rate: 5.4,
            games: (total_games as f32 * 0.054) as u32,
            with_boots: true,
        },
        ItemSetStat {
            items: vec![stack(c0, 1), stack(b2, 1), stack(c1, 1)],
            win_rate: round1(base_wr + 1.5),
            pick_rate: 4.1,
            games: (total_games as f32 * 0.041) as u32,
            with_boots: true,
        },
        // 3-item without boots
        ItemSetStat {
            items: vec![stack(c0, 1), stack(c1, 1), stack(c2, 1)],
            win_rate: round1(base_wr + 3.4),
            pick_rate: 24.8,
            games: (total_games as f32 * 0.248) as u32,
            with_boots: false,
        },
        ItemSetStat {
            items: vec![stack(c0, 1), stack(c1, 1), stack(s0, 1)],
            win_rate: round1(base_wr + 2.3),
            pick_rate: 16.5,
            games: (total_games as f32 * 0.165) as u32,
            with_boots: false,
        },
        ItemSetStat {
            items: vec![stack(c0, 1), stack(c1, 1), stack(s1, 1)],
            win_rate: round1(base_wr + 2.7),
            pick_rate: 10.9,
            games: (total_games as f32 * 0.109) as u32,
            with_boots: false,
        },
        ItemSetStat {
            items: vec![stack(c0, 1), stack(s0, 1), stack(c2, 1)],
            win_rate: round1(base_wr + 1.9),
            pick_rate: 7.4,
            games: (total_games as f32 * 0.074) as u32,
            with_boots: false,
        },
        // 2-item sets (without boots)
        ItemSetStat {
            items: vec![stack(c0, 1), stack(c1, 1)],
            win_rate: round1(base_wr + 1.6),
            pick_rate: 41.2,
            games: (total_games as f32 * 0.412) as u32,
            with_boots: false,
        },
        ItemSetStat {
            items: vec![stack(c0, 1), stack(s0, 1)],
            win_rate: round1(base_wr + 0.8),
            pick_rate: 14.3,
            games: (total_games as f32 * 0.143) as u32,
            with_boots: false,
        },
        ItemSetStat {
            items: vec![stack(c1, 1), stack(c2, 1)],
            win_rate: round1(base_wr + 2.2),
            pick_rate: 8.7,
            games: (total_games as f32 * 0.087) as u32,
            with_boots: false,
        },
        // 2-item sets (with boots)
        ItemSetStat {
            items: vec![stack(c0, 1), stack(b0, 1)],
            win_rate: round1(base_wr + 1.0),
            pick_rate: 44.6,
            games: (total_games as f32 * 0.446) as u32,
            with_boots: true,
        },
        ItemSetStat {
            items: vec![stack(c0, 1), stack(b1, 1)],
            win_rate: round1(base_wr + 0.3),
            pick_rate: 15.1,
            games: (total_games as f32 * 0.151) as u32,
            with_boots: true,
        },
    ];

    BuildAnalytics {
        total_games,
        summoner_spells,
        starting_sets,
        early_items,
        core_sets,
        boots,
        item_1,
        item_2,
        item_3,
        item_4,
        item_5,
    }
}
