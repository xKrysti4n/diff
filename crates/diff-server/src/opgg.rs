//! One-shot export from OP.GG's public champion pages. Keep the provider's
//! region, patch and queue together and never merge with SQLite samples.
use std::collections::HashMap;
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use diff_types::{
    BuildAnalytics, ChampionBuild, ChampionId, GameMode, ItemBuildPath, ItemId, ItemSetStat,
    ItemSlotStat, ItemStack, MatchupEntry, MetaSnapshot, Role, RuneId, RunePageSetup, SkillKey,
    SpellPairStat, SummonerSpellId, Tier, TierListEntry, build_key,
};
use serde::Deserialize;
use serde_json::Value;
use tracing::{info, warn};

struct Target {
    slug: String,
    lane: String,
    entry: TierListEntry,
}

struct Query<'a> {
    region: &'a str,
    tier: &'a str,
    mode: GameMode,
}

impl Query<'_> {
    fn url(&self, target: Option<&Target>) -> String {
        if self.mode == GameMode::Aram {
            let path = target
                .map(|t| format!("/{}/build", t.slug))
                .unwrap_or_default();
            format!("https://op.gg/lol/modes/aram{path}?region={}", self.region)
        } else {
            let path = target
                .map(|t| format!("/{}/build/{}", t.slug, t.lane))
                .unwrap_or_default();
            format!(
                "https://op.gg/lol/champions{path}?region={}&tier={}&type=ranked",
                self.region, self.tier
            )
        }
    }

    fn matches(&self, obj: &Value) -> bool {
        obj["region"] == self.region
            && obj["tier"] == self.tier
            && (self.mode == GameMode::Aram || obj["type"] == "ranked")
    }
}

// Next.js splits a single record across script tags. Decode the JS string
// literals first, then inspect JSON records without depending on chunk IDs.
fn records(html: &str) -> Vec<Value> {
    let mut stream = String::new();
    for part in html.split("self.__next_f.push([1,").skip(1) {
        if let Ok(chunk) = String::deserialize(&mut serde_json::Deserializer::from_str(part)) {
            stream.push_str(&chunk);
        }
    }
    stream
        .lines()
        .filter_map(|line| {
            let (_, json) = line.split_once(':')?;
            serde_json::from_str(json).ok()
        })
        .collect()
}

fn objects<'a>(values: &'a [Value], out: &mut Vec<&'a Value>) {
    for value in values {
        match value {
            Value::Array(children) => objects(children, out),
            Value::Object(map) => {
                out.push(value);
                for child in map.values() {
                    objects(std::slice::from_ref(child), out);
                }
            }
            _ => {}
        }
    }
}

fn id(value: &Value) -> Result<u32> {
    serde_json::from_value::<u32>(value.clone())
        .ok()
        .filter(|v| *v > 0)
        .context("invalid ID")
}

fn percent(value: &Value, scale: f64) -> Result<f32> {
    let n = value.as_f64().context("missing rate")? * scale;
    ensure!((0.0..=100.0).contains(&n), "invalid rate");
    Ok(n as f32)
}

fn rankings(html: &str, query: &Query<'_>) -> Result<(String, Vec<Target>)> {
    let data = records(html);
    let mut nodes = Vec::new();
    objects(&data, &mut nodes);
    let aram = query.mode == GameMode::Aram;
    let patch = nodes
        .iter()
        .filter(|v| query.matches(v))
        .find_map(|v| {
            if aram {
                v["patch"].as_str()
            } else if v["position"] == "all" {
                v["version"].as_str()
            } else {
                None
            }
        })
        .filter(|v| !v.is_empty())
        .context("missing OP.GG patch or mismatched filters")?;
    let ids: HashMap<_, _> = nodes
        .iter()
        .filter_map(|v| Some((v["key"].as_str()?, ChampionId(id(&v["id"]).ok()?))))
        .collect();
    let rows = nodes
        .iter()
        .filter_map(|v| v[if aram { "champions" } else { "data" }].as_array())
        .find(|rows| {
            rows.first().is_some_and(|r| {
                r.get(if aram { "win_rate" } else { "positionName" })
                    .is_some()
            })
        })
        .context("missing OP.GG rankings")?;
    let mut targets = Vec::new();
    for row in rows {
        if row["is_rip"] == true || (aram && row["tier"].is_null()) {
            continue;
        }
        let slug = row["key"].as_str().context("missing champion key")?;
        ensure!(valid_key(slug), "unexpected champion key");
        let lane = row["positionName"].as_str().unwrap_or_default();
        let role = match lane {
            "TOP" => Some(Role::Top),
            "MID" => Some(Role::Mid),
            "JUNGLE" => Some(Role::Jungle),
            "ADC" => Some(Role::Adc),
            "SUPPORT" => Some(Role::Support),
            "" if aram => None,
            _ => bail!("unknown position {lane}"),
        };
        let tier = match row[if aram { "tier" } else { "positionTier" }].as_u64() {
            Some(0) => Tier::SPlus,
            Some(1) => Tier::S,
            Some(2) => Tier::A,
            Some(3) => Tier::B,
            Some(4) => Tier::C,
            Some(5) => Tier::D,
            _ => bail!("invalid tier for {slug}"),
        };
        let rate = |ranked: &str, other: &str| {
            if aram {
                percent(&row[other], 100.)
            } else {
                percent(&row[ranked], 1.)
            }
        };
        let entry = TierListEntry {
            champion_id: *ids.get(slug).context("missing champion ID")?,
            role,
            tier,
            win_rate: rate("positionWinRate", "win_rate")?,
            pick_rate: rate("positionPickRate", "pick_rate")?,
            ban_rate: if aram {
                0.
            } else {
                percent(&row["positionBanRate"], 1.)?
            },
            matches: 0,
            trend: 0,
            counters: row["positionCounters"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|c| ids.get(c["key"].as_str()?).copied())
                .collect(),
        };
        targets.push(Target {
            slug: slug.into(),
            lane: lane.to_ascii_lowercase(),
            entry,
        });
    }
    ensure!(!targets.is_empty(), "empty OP.GG rankings");
    targets.sort_by_key(|t| t.entry.tier);
    Ok((patch.into(), targets))
}

fn valid_key(key: &str) -> bool {
    !key.is_empty()
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn games(s: &str) -> Option<u32> {
    s.strip_suffix(" games")
        .or_else(|| s.strip_suffix(" game"))?
        .replace(',', "")
        .parse()
        .ok()
}

// Public build tables display pick rate, number of games and win rate.
// Later item slots omit pick rate, so use those only for situational choices.
fn tables(
    html: &str,
    spells: &HashMap<&str, SummonerSpellId>,
) -> (BuildAnalytics, Vec<SkillKey>, Vec<ItemId>) {
    let mut stats = BuildAnalytics::default();
    let mut skills = Vec::new();
    let mut situational = Vec::new();
    for table in html.split("<table").skip(1) {
        let Some((table, _)) = table.split_once("</table>") else {
            continue;
        };
        let Some((head, body)) = table.split_once("</thead>") else {
            continue;
        };
        for row in body
            .split("<tr")
            .skip(1)
            .filter_map(|s| s.split_once("</tr>").map(|v| v.0))
        {
            let mut items: Vec<ItemStack> = Vec::new();
            let mut pair = Vec::new();
            let mut rates = Vec::new();
            let mut count = None;
            let mut order = Vec::new();
            for part in row.split('<') {
                let Some((tag, text)) = part.split_once('>') else {
                    continue;
                };
                let text = text.trim();
                if tag.starts_with("img ") {
                    if let Some((_, tail)) = tag.split_once("/item/")
                        && let Some((raw, _)) = tail.split_once(".png")
                        && let Ok(n) = raw.parse()
                    {
                        items.push(ItemStack {
                            item_id: ItemId(n),
                            count: 1,
                        });
                    }
                    if let Some((_, tail)) = tag.split_once("/spell/")
                        && let Some((name, _)) = tail.split_once(".png")
                        && let Some(spell) = spells.get(name)
                    {
                        pair.push(*spell);
                    }
                }
                if let Some(rate) = text
                    .strip_suffix('%')
                    .and_then(|v| v.parse::<f32>().ok())
                    .filter(|v| (0.0..=100.).contains(v))
                {
                    rates.push(rate);
                } else if let Some(n) = games(text) {
                    count = Some(n);
                } else if let Ok(n) = text.parse::<u8>()
                    && n > 0
                    && let Some(item) = items.last_mut()
                {
                    item.count = n;
                }
                match text {
                    "Q" => order.push(SkillKey::Q),
                    "W" => order.push(SkillKey::W),
                    "E" => order.push(SkillKey::E),
                    "R" => order.push(SkillKey::R),
                    _ => {}
                }
            }
            if order.len() >= 15 && skills.is_empty() {
                // The three skill priority icons precede the per-level sequence.
                skills = order.split_off(3);
            }
            let Some(games) = count else { continue };
            if let [item] = items.as_slice()
                && rates.len() == 1
                && !situational.contains(&item.item_id)
            {
                situational.push(item.item_id);
            }
            let &[pick_rate, win_rate] = rates.as_slice() else {
                continue;
            };
            if let [a, b] = pair.as_slice() {
                stats.summoner_spells.push(SpellPairStat {
                    spells: [*a, *b],
                    win_rate,
                    pick_rate,
                    games,
                });
            }
            if items.is_empty() {
                continue;
            }
            let set = ItemSetStat {
                items,
                win_rate,
                pick_rate,
                games,
                with_boots: false,
            };
            if head.contains("Core builds") {
                stats.core_sets.push(set);
            } else if head.contains("Boots") && set.items.len() == 1 {
                stats.boots.push(ItemSlotStat {
                    item_id: Some(set.items[0].item_id),
                    win_rate,
                    pick_rate,
                    games,
                    avg_time_min: None,
                });
            } else if head.contains("Starter items") {
                stats.starting_sets.push(set);
            }
        }
    }
    (stats, skills, situational)
}

fn matchups(html: &str, target: &Target, roster: &[Target]) -> Vec<MatchupEntry> {
    html.split("<a ")
        .skip(1)
        .filter_map(|anchor| {
            let (link, body) = anchor.split_once('>')?;
            let key = link
                .split_once("target_champion=")?
                .1
                .split(['&', '"'])
                .next()?;
            let opponent = roster
                .iter()
                .find(|r| r.slug == key && r.lane == target.lane)?;
            let mut fields = body
                .split_once("</a>")?
                .0
                .split('<')
                .filter_map(|part| part.split_once('>').map(|v| v.1.trim()));
            let win_rate = fields.find_map(|s| s.strip_suffix('%')?.parse::<f32>().ok())?;
            let matches = fields.find_map(|s| s.replace(',', "").parse().ok())?;
            if !(0.0..=100.0).contains(&win_rate) || matches == 0 {
                return None;
            }
            let expected = crate::aggregator::expected_matchup_wr(
                target.entry.win_rate,
                opponent.entry.win_rate,
            );
            Some(MatchupEntry {
                opponent_id: opponent.entry.champion_id,
                win_rate,
                matches,
                delta: win_rate - expected,
            })
        })
        .collect()
}

fn build(
    html: &str,
    query: &Query<'_>,
    patch: &str,
    target: &Target,
    roster: &[Target],
) -> Result<ChampionBuild> {
    let data = records(html);
    let mut nodes = Vec::new();
    objects(&data, &mut nodes);
    let entry = &target.entry;
    ensure!(
        nodes.iter().any(|v| query.matches(v)
            && v["patch"] == patch
            && (query.mode == GameMode::Aram
                || (v["championId"] == entry.champion_id.0 && v["position"] == target.lane))),
        "build filters or patch changed"
    );
    let page = nodes
        .iter()
        .find(|v| v["championKey"] == target.slug && v["selectedPerkIds"].is_array())
        .context("no matching rune page")?;
    let selected_perk_ids: Vec<RuneId> = serde_json::from_value(page["selectedPerkIds"].clone())?;
    ensure!(
        selected_perk_ids.len() == 9 && selected_perk_ids.iter().all(|v| v.0 > 0),
        "invalid rune page"
    );
    let runes = RunePageSetup {
        name: format!("{} • OP.GG", target.slug),
        primary_style_id: id(&page["primaryStyleId"])?,
        sub_style_id: id(&page["subStyleId"])?,
        selected_perk_ids,
    };
    let spells = nodes
        .iter()
        .filter(|v| v["metaType"] == "spell")
        .filter_map(|v| {
            let name = v["children"][3]["src"]
                .as_str()?
                .split_once("/spell/")?
                .1
                .strip_suffix(".png")?;
            Some((name, SummonerSpellId(id(&v["metaId"]).ok()?)))
        })
        .collect();
    let (mut analytics, skill_order, situational) = tables(html, &spells);
    analytics.total_games = html
        .split_once("<meta name=\"description\" content=\"")
        .and_then(|(_, s)| s.split_once('"'))
        .and_then(|(desc, _)| desc.split_once(" games ("))
        .and_then(|(s, _)| s.split_whitespace().next_back())
        .and_then(|n| n.replace(',', "").parse().ok())
        .unwrap_or_default();
    let summoner_spells = analytics
        .summoner_spells
        .first()
        .context("missing spells")?
        .spells;
    let expand = |set: &ItemSetStat| {
        set.items
            .iter()
            .flat_map(|i| std::iter::repeat_n(i.item_id, i.count as usize))
            .collect()
    };
    let items = ItemBuildPath {
        starter: analytics
            .starting_sets
            .first()
            .map(expand)
            .unwrap_or_default(),
        core: expand(analytics.core_sets.first().context("missing core build")?),
        boots: analytics.boots.iter().filter_map(|v| v.item_id).collect(),
        situational,
    };
    Ok(ChampionBuild {
        champion_id: entry.champion_id,
        role: entry.role,
        mode: query.mode,
        patch: patch.into(),
        win_rate: entry.win_rate,
        pick_rate: entry.pick_rate,
        runes,
        summoner_spells,
        skill_order,
        items,
        analytics,
        matchups: matchups(html, target, roster),
        augments: vec![],
    })
}

async fn fetch(client: &reqwest::Client, url: &str) -> Result<String> {
    for attempt in 0..=2 {
        let result = async {
            client
                .get(url)
                .send()
                .await?
                .error_for_status()?
                .text()
                .await
        }
        .await;
        match result {
            Ok(html) => return Ok(html),
            Err(e)
                if attempt < 2
                    && (e.is_timeout()
                        || e.is_connect()
                        || e.status().is_some_and(|s| s.is_server_error())) =>
            {
                tokio::time::sleep(Duration::from_secs(5 << attempt)).await;
            }
            Err(e) => return Err(e.into()),
        }
    }
    unreachable!()
}

pub async fn sync() -> Result<()> {
    let setting = |key, default: &str| {
        std::env::var(key)
            .unwrap_or_else(|_| default.to_owned())
            .to_ascii_lowercase()
    };
    let region = setting("OPGG_REGION", "euw");
    let tier = setting("OPGG_TIER", "emerald_plus");
    let champion = setting("OPGG_CHAMPION", "");
    ensure!(
        valid_key(&region) && valid_key(&tier),
        "invalid OP.GG filters"
    );
    let modes: &[_] = match setting("OPGG_MODE", "ranked").as_str() {
        "ranked" => &[GameMode::RankedSolo],
        "aram" => &[GameMode::Aram],
        "both" => &[GameMode::RankedSolo, GameMode::Aram],
        _ => bail!("OPGG_MODE must be ranked, aram or both"),
    };
    let client = reqwest::Client::builder()
        .user_agent("diff-server/0.1 (OP.GG meta collector)")
        .timeout(Duration::from_secs(30))
        .build()?;
    let mut snap = MetaSnapshot::default();
    for &mode in modes {
        let query = Query {
            mode,
            region: &region,
            tier: if mode == GameMode::Aram { "all" } else { &tier },
        };
        if !snap.patch.is_empty() {
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
        let (patch, roster) = rankings(&fetch(&client, &query.url(None)).await?, &query)?;
        ensure!(
            snap.patch.is_empty() || snap.patch == patch,
            "inconsistent patches"
        );
        snap.patch = patch;
        let targets: Vec<_> = roster
            .iter()
            .filter(|t| champion.is_empty() || t.slug == champion)
            .collect();
        let mut entries = Vec::new();
        let total = targets.len();
        ensure!(total > 0, "no matching champion for {mode:?}");
        info!(
            ?mode,
            region,
            tier = query.tier,
            patch = snap.patch,
            total,
            "Collecting OP.GG builds"
        );
        let before = snap.builds.len();
        for (index, t) in targets.into_iter().enumerate() {
            tokio::time::sleep(Duration::from_secs(2)).await;
            let html = fetch(&client, &query.url(Some(t))).await?;
            let mut entry = t.entry.clone();
            match build(&html, &query, &snap.patch, t, &roster) {
                Ok(b) => {
                    entry.matches = b.analytics.total_games;
                    snap.builds
                        .insert(build_key(mode, b.champion_id, b.role), b);
                }
                Err(error) => {
                    warn!(champion=t.slug,role=t.lane,%error,"Skipping incomplete OP.GG build")
                }
            }
            entries.push(entry);
            if (index + 1) % 25 == 0 {
                info!(processed = index + 1, total, "OP.GG progress");
            }
            ensure!(
                index < 4 || snap.builds.len() > before,
                "no usable builds in first five pages"
            );
        }
        ensure!(
            (snap.builds.len() - before) * 10 >= total * 9,
            "less than 90% build coverage, keeping previous export"
        );
        snap.tier_lists.insert(mode, entries);
    }
    let path = if champion.is_empty() {
        "meta-dataset.json"
    } else {
        "opgg-sample.json"
    };
    let temp = format!("{path}.{}.tmp", std::process::id());
    std::fs::write(&temp, serde_json::to_vec_pretty(&snap)?)?;
    std::fs::rename(temp, path)?;
    info!(path, builds = snap.builds.len(), "Exported OP.GG snapshot");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn scripts(value: Value) -> String {
        let line = format!("1:{value}\n");
        let (a, b) = line.split_at(line.len() / 2);
        [a, b]
            .map(|s| format!("<script>self.__next_f.push([1,{}])</script>", json!(s)))
            .concat()
    }

    #[test]
    fn ranked_joins_ids_by_slug_and_rejects_wrong_region() {
        let query = Query {
            mode: GameMode::RankedSolo,
            region: "euw",
            tier: "emerald_plus",
        };
        let html = scripts(json!([
            {"params":{"type":"ranked","region":"euw","tier":"emerald_plus","position":"all","version":"17.1"}},
            {"data":[{"key":"two","id":2},{"key":"one","id":1}]},
            {"data":[{"key":"one","positionName":"MID","positionTier":0,"positionWinRate":51.5,"positionPickRate":5,"positionBanRate":2,"positionCounters":[{"key":"two"}]},
            {"key":"two","positionName":"MID","positionTier":2,"positionWinRate":50,"positionPickRate":6,"positionBanRate":3}]}
        ]));
        let (patch, rows) = rankings(&html, &query).unwrap();
        assert_eq!(patch, "17.1");
        assert_eq!(rows[0].entry.counters, [ChampionId(2)]);
        assert_eq!(rows[0].entry.win_rate, 51.5);
        assert_eq!(rows[0].entry.tier, Tier::SPlus);
        let result = matchups(
            r#"<a href="?target_champion=two"><strong>49%</strong><span>1,212</span></a>"#,
            &rows[0],
            &rows,
        );
        assert_eq!(result[0].matches, 1212);
        assert!((result[0].delta + 2.5).abs() < 0.001);
        assert!(
            rankings(
                &html,
                &Query {
                    region: "kr",
                    ..query
                }
            )
            .is_err()
        );
    }

    #[test]
    fn aram_scales_fractions_and_has_no_lane() {
        let query = Query {
            mode: GameMode::Aram,
            region: "euw",
            tier: "all",
        };
        let html = scripts(
            json!([{"query":{"region":"euw","tier":"all","patch":"17.1"}},
            {"champions":[{"id":1,"key":"one","win_rate":0.51,"pick_rate":0.03,"tier":2}]}]),
        );
        let (_, rows) = rankings(&html, &query).unwrap();
        assert_eq!(rows[0].entry.win_rate, 51.);
        assert_eq!(rows[0].entry.pick_rate, 3.);
        assert_eq!(rows[0].entry.role, None);
        assert!(build(&html, &query, "17.2", &rows[0], &rows).is_err());
    }

    #[test]
    fn build_preserves_stacks_and_separate_sample_sizes() {
        let html = r#"<table><thead>Starter items</thead><tbody><tr><td><img src="/item/1.png"><span>2</span></td><td>32%<span>1,020 games</span></td><td>51%</td></tr></tbody></table>
        <table><thead>Core builds</thead><tbody><tr><td><img src="/item/2.png"></td><td>3%<span>10 games</span></td><td>60%</td></tr></tbody></table>"#;
        let (stats, _, _) = tables(html, &HashMap::new());
        assert_eq!(stats.starting_sets[0].items[0].count, 2);
        assert_eq!(stats.starting_sets[0].games, 1020);
        assert_eq!(stats.core_sets[0].games, 10);
        assert_eq!(stats.core_sets[0].win_rate, 60.);
    }
}
