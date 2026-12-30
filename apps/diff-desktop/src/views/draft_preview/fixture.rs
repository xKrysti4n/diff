//! Synthetic, reproducible lobby. No service, live client or player history.
use diff_types::{
    BuildAnalytics, ChampionBuild, ChampionId, GameMode, ItemBuildPath, ItemId, ItemSetStat,
    ItemSlotStat, ItemStack, Role, RuneId, RunePageSetup, SkillKey, SpellPairStat, SummonerSpellId,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Stage {
    Bans,
    First,
    Open,
    Mid,
    Late,
    Final,
    Game,
}

use Stage::*;

impl Stage {
    pub const ALL: [Self; 7] = [Bans, First, Open, Mid, Late, Final, Game];
    pub fn label(self) -> &'static str {
        match self {
            Bans => "Bans",
            First => "First pick",
            Open => "Picked first",
            Mid => "Mid draft",
            Late => "Matchup",
            Final => "Final draft",
            Game => "In game",
        }
    }
    pub fn next(self) -> Self {
        match self {
            Bans => First,
            First => Open,
            Open => Mid,
            Mid => Late,
            Late => Final,
            Final => Game,
            Game => Bans,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Candidate {
    pub id: u32,
    pub wr: f32,
    pub games: u32,
    pub pool: bool,
    pub ban: f32,
    pub vs: [f32; 2],
    pub impact: [f32; 2],
}

pub(super) const PICKS: [Candidate; 11] = [
    Candidate {
        id: 103,
        wr: 52.8,
        games: 82340,
        pool: true,
        ban: 11.4,
        vs: [54.1, 49.8],
        impact: [4.6, 1.4],
    },
    Candidate {
        id: 105,
        wr: 51.3,
        games: 32362,
        pool: false,
        ban: 12.8,
        vs: [55.8, 50.9],
        impact: [3.8, 0.5],
    },
    Candidate {
        id: 7,
        wr: 51.2,
        games: 52613,
        pool: false,
        ban: 16.9,
        vs: [54.9, 53.4],
        impact: [3.5, 2.8],
    },
    Candidate {
        id: 245,
        wr: 51.9,
        games: 41063,
        pool: false,
        ban: 6.4,
        vs: [52.9, 51.7],
        impact: [3.3, 2.2],
    },
    Candidate {
        id: 711,
        wr: 52.5,
        games: 36466,
        pool: true,
        ban: 6.8,
        vs: [53.6, 56.2],
        impact: [2.9, 4.8],
    },
    Candidate {
        id: 134,
        wr: 52.1,
        games: 67384,
        pool: true,
        ban: 8.2,
        vs: [51.3, 52.4],
        impact: [2.3, 2.0],
    },
    Candidate {
        id: 99,
        wr: 51.7,
        games: 39128,
        pool: true,
        ban: 5.3,
        vs: [53.1, 48.2],
        impact: [2.1, -1.3],
    },
    Candidate {
        id: 112,
        wr: 51.6,
        games: 36684,
        pool: false,
        ban: 5.1,
        vs: [52.2, 49.3],
        impact: [1.7, -0.5],
    },
    Candidate {
        id: 84,
        wr: 50.6,
        games: 89365,
        pool: true,
        ban: 21.8,
        vs: [49.6, 54.3],
        impact: [-0.4, 3.7],
    },
    Candidate {
        id: 517,
        wr: 50.9,
        games: 75482,
        pool: true,
        ban: 13.2,
        vs: [48.9, 51.5],
        impact: [-0.8, 2.5],
    },
    Candidate {
        id: 55,
        wr: 50.5,
        games: 59467,
        pool: false,
        ban: 23.2,
        vs: [50.9, 52.2],
        impact: [0.5, 1.4],
    },
];

#[derive(Clone, Copy)]
pub(super) struct Lobby {
    pub stage: Stage,
    pub selected: usize,
    pub banned: usize,
    pub locked: bool,
    pub rival: usize,
}
impl Default for Lobby {
    fn default() -> Self {
        Self {
            stage: Late,
            selected: 0,
            banned: 10,
            locked: false,
            rival: 0,
        }
    }
}

impl Lobby {
    pub fn jump(&mut self, stage: Stage) {
        let continuing =
            self.locked && matches!((self.stage, stage), (Open | Mid, Mid | Late) | (Late, Late));
        self.stage = stage;
        self.locked = continuing || matches!(stage, Open | Final | Game);
    }
    pub fn advance(&mut self) {
        if self.stage == Game {
            self.locked = false
        }
        if self.stage == First || self.stage == Late {
            self.locked = true
        }
        self.stage = self.stage.next();
    }
    pub fn opponent(self) -> Option<u32> {
        matches!(self.stage, Late | Final | Game).then_some([61, 157][self.rival])
    }
    pub fn teams(self) -> [[u32; 5]; 2] {
        let me = if self.locked {
            PICKS[self.selected].id
        } else {
            0
        };
        let mid = self.opponent().unwrap_or_default();
        match self.stage {
            Bans | First | Open => [[0, 0, me, 0, 0], [0; 5]],
            Mid => [[0, 254, me, 222, 0], [516, 234, 0, 202, 0]],
            Late => [[114, 254, me, 222, 117], [516, 234, mid, 202, 0]],
            Final | Game => [[114, 254, me, 222, 117], [516, 234, mid, 202, 111]],
        }
    }
    pub fn count(self) -> usize {
        self.teams().iter().flatten().filter(|&&id| id != 0).count()
    }
    pub fn base(self) -> Option<f32> {
        match self.stage {
            Bans | First | Open => None,
            Mid => Some(49.2),
            Late => Some([48.6, 47.9][self.rival]),
            Final | Game => Some([47.7, 47.3][self.rival]),
        }
    }
    pub fn preview(self, pick: usize) -> Option<f32> {
        let c = PICKS[pick];
        self.base().map(|p| {
            p + if self.opponent().is_some() {
                c.impact[self.rival]
            } else {
                c.wr - 50.
            }
        })
    }
    pub fn current(self) -> Option<f32> {
        if self.locked {
            self.preview(self.selected)
        } else {
            self.base()
        }
    }
}

pub(super) fn preset(l: Lobby, patch: &str, counter: bool) -> ChampionBuild {
    let pick = PICKS[l.selected];
    let matchup = counter && l.opponent().is_some();
    let melee = matches!(pick.id, 105 | 245 | 84 | 517 | 55);
    let armor = matchup && l.rival == 1;
    let burst = if melee { 3100 } else { 6655 };
    let core = if armor {
        [burst, 3157, 4645]
    } else if matchup {
        [if melee { 3152 } else { 3118 }, 4645, 3089]
    } else {
        [burst, 4645, 3089]
    };
    let perks = if matchup && !melee && !armor {
        [8214, 8226, 8210, 8237, 8139, 8106, 5005, 5008, 5001]
    } else if armor {
        [8112, 8139, 8140, 8106, 8226, 8210, 5005, 5008, 5011]
    } else {
        [8112, 8143, 8140, 8106, 8226, 8237, 5005, 5008, 5001]
    };
    let total = if matchup {
        if armor { 2180 } else { 3540 }
    } else {
        pick.games
    };
    let win = if matchup { pick.vs[l.rival] } else { pick.wr };
    let spell = if armor {
        3
    } else if melee || !matchup {
        14
    } else {
        12
    };
    let rate = if armor {
        54.2
    } else if matchup {
        65.3
    } else {
        72.4
    };
    let pairs = [
        (spell, rate),
        (if spell == 14 { 12 } else { 14 }, 97.0 - rate),
    ]
    .map(|(id, pr)| SpellPairStat {
        spells: [SummonerSpellId(4), SummonerSpellId(id)],
        pick_rate: pr,
        win_rate: win,
        games: (total as f32 * pr / 100.) as u32,
    });
    let slots = |ids: [u32; 3], minute: u8| {
        ids.into_iter()
            .zip([58., 27., 15.])
            .map(|(id, pr)| ItemSlotStat {
                item_id: Some(ItemId(id)),
                pick_rate: pr,
                win_rate: win + (pr - 50.) / 30.,
                games: (total as f32 * pr / 100.) as u32,
                avg_time_min: Some(minute),
            })
            .collect()
    };
    let stats = [core, [2503, 6653, 3157], [3152, 3100, 4645]]
        .into_iter()
        .zip([55., 17., 11.])
        .map(|(items, pr)| ItemSetStat {
            items: items
                .map(|id| ItemStack {
                    item_id: ItemId(id),
                    count: 1,
                })
                .to_vec(),
            pick_rate: pr,
            win_rate: win + (55. - pr) / 80.,
            games: (total as f32 * pr / 100.) as u32,
            with_boots: false,
        })
        .collect();
    use SkillKey::*;
    let [a, b, c] = match pick.id {
        105 => [E, W, Q],
        245 | 84 | 55 => [Q, E, W],
        7 | 517 => [W, Q, E],
        112 => [E, Q, W],
        99 => [E, Q, W],
        _ => [Q, W, E],
    };
    ChampionBuild {
        champion_id: ChampionId(pick.id),
        mode: GameMode::RankedSolo,
        role: Some(Role::Mid),
        patch: patch.to_string(),
        win_rate: win,
        pick_rate: pick.games as f32 / 7000.,
        runes: RunePageSetup {
            name: "Draft preview".into(),
            primary_style_id: if perks[0] == 8214 { 8200 } else { 8100 },
            sub_style_id: if perks[0] == 8214 { 8100 } else { 8200 },
            selected_perk_ids: perks.map(RuneId).to_vec(),
        },
        summoner_spells: pairs[0].spells,
        skill_order: vec![a, b, c, a, a, R, a, b, a, b, R, b, b, c, c, R, c, c],
        items: ItemBuildPath {
            starter: vec![ItemId(1056), ItemId(2003)],
            boots: vec![ItemId(3020)],
            core: core.map(ItemId).to_vec(),
            situational: [3135, 3102, 3157, 3089, 6653].map(ItemId).to_vec(),
        },
        matchups: vec![],
        augments: vec![],
        analytics: BuildAnalytics {
            total_games: total,
            summoner_spells: pairs.to_vec(),
            core_sets: stats,
            boots: slots([3020, 3158, 3111], 12),
            item_1: slots([core[0], 2503, 3152], 10),
            item_2: slots([4645, 3157, 6653], 18),
            item_3: slots([3089, 3157, 4645], 23),
            item_4: slots([3135, 3089, 3102], 30),
            item_5: slots([3157, 3102, 3135], 34),
            ..Default::default()
        },
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn first_pick_survives_reveals_and_game_keeps_final_estimate() {
        let mut l = Lobby::default();
        l.jump(First);
        assert!(l.current().is_none() && l.opponent().is_none());
        for count in [1, 6, 9, 10] {
            l.advance();
            assert_eq!(l.count(), count);
            assert!(l.locked);
            assert_eq!(l.teams()[0][2], 103);
        }
        let final_estimate = l.current();
        l.advance();
        assert_eq!(l.current(), final_estimate);
    }
    #[test]
    fn jumping_forward_keeps_a_first_pick_until_the_recap() {
        let mut l = Lobby::default();
        l.jump(First);
        l.advance();
        assert!(l.current().is_none());
        for stage in [Mid, Late, Final, Game] {
            l.jump(stage);
            assert!(l.locked && l.current().is_some());
        }
        l.jump(Late);
        assert!(!l.locked);
    }
    #[test]
    fn preview_is_not_the_current_estimate() {
        let mut l = Lobby::default();
        let before = l.current();
        l.selected = 2;
        assert_eq!(l.current(), before);
        let predicted = l.preview(2);
        assert_ne!(predicted, before);
        l.locked = true;
        assert_eq!(l.current(), predicted);
    }
    #[test]
    fn matchup_changes_runes_spells_and_items() {
        let l = Lobby::default();
        let a = preset(l, "test", false);
        let b = preset(l, "test", true);
        assert_ne!(a.runes.selected_perk_ids, b.runes.selected_perk_ids);
        assert_ne!(a.summoner_spells, b.summoner_spells);
        assert_ne!(a.items.core, b.items.core);
        assert_eq!(b.analytics.summoner_spells.len(), 2);
    }
}
