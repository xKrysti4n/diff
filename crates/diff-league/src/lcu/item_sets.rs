use diff_types::ItemSetSetup;
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LcuSummonerIdentity {
    pub summoner_id: String,
    pub account_id: Option<u64>,
}

fn id_string(value: &Value) -> Option<String> {
    match value {
        Value::String(text) if !text.is_empty() => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

pub fn parse_summoner_identity(value: &Value) -> Option<LcuSummonerIdentity> {
    let summoner_id = id_string(value.get("summonerId")?)?;
    let account_id = value.get("accountId").and_then(|id| match id {
        Value::Number(number) => number.as_u64(),
        Value::String(text) => text.parse::<u64>().ok(),
        _ => None,
    });
    Some(LcuSummonerIdentity {
        summoner_id,
        account_id,
    })
}

fn fnv1a64(bytes: &[u8], seed: u64) -> u64 {
    let mut hash = seed;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100_0000_01b3);
    }
    hash
}

/// Deterministic UUID-shaped identifier for a diff item set (one per champion + map scope).
pub fn deterministic_item_set_uid(champion_id: u32, map_ids: &[u32]) -> String {
    let mut seed = format!("diff-item-set:{champion_id}:");
    for map_id in map_ids {
        seed.push_str(&map_id.to_string());
        seed.push(',');
    }
    let high = fnv1a64(seed.as_bytes(), 0xcbf2_9ce4_8422_2325);
    let low = fnv1a64(seed.as_bytes(), 0x8422_2325_cbf2_9ce4);
    let mut bytes = [0u8; 16];
    bytes[..8].copy_from_slice(&high.to_be_bytes());
    bytes[8..].copy_from_slice(&low.to_be_bytes());
    bytes[6] = (bytes[6] & 0x0f) | 0x40; // UUID v4-shaped
    bytes[8] = (bytes[8] & 0x3f) | 0x80; // RFC 4122 variant
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0],
        bytes[1],
        bytes[2],
        bytes[3],
        bytes[4],
        bytes[5],
        bytes[6],
        bytes[7],
        bytes[8],
        bytes[9],
        bytes[10],
        bytes[11],
        bytes[12],
        bytes[13],
        bytes[14],
        bytes[15]
    )
}

pub fn build_lcu_item_set(setup: &ItemSetSetup) -> Value {
    let blocks: Vec<Value> = setup
        .blocks
        .iter()
        .filter(|block| !block.item_ids.is_empty())
        .map(|block| {
            json!({
                "type": block.title,
                "items": block
                    .item_ids
                    .iter()
                    .map(|id| json!({ "id": id.0.to_string(), "count": 1 }))
                    .collect::<Vec<_>>()
            })
        })
        .collect();

    json!({
        "uid": deterministic_item_set_uid(setup.champion_id.0, &setup.map_ids),
        "title": setup.title,
        "type": "custom",
        "mode": "any",
        "map": "any",
        "associatedChampions": [setup.champion_id.0],
        "associatedMaps": setup.map_ids,
        "blocks": blocks,
        "preferredItemSlots": [],
        "sortrank": 0,
        "startedFrom": "blank"
    })
}

/// Merge one diff item set into a League Client item-set collection. Earlier diff sets for
/// the same champion + map scope are replaced; all other user item sets are preserved.
pub fn merge_item_set_collection(mut collection: Value, new_set: Value) -> Value {
    if !collection.is_object() {
        collection = json!({ "accountId": 0, "itemSets": [], "timestamp": 0 });
    }
    let Some(object) = collection.as_object_mut() else {
        return collection;
    };
    let sets_value = object
        .entry("itemSets".to_string())
        .or_insert_with(|| json!([]));
    if !sets_value.is_array() {
        *sets_value = json!([]);
    }
    let Some(sets) = sets_value.as_array_mut() else {
        return collection;
    };

    let new_champions = new_set.get("associatedChampions").cloned();
    let new_maps = new_set.get("associatedMaps").cloned();
    sets.retain(|existing| {
        let is_ours = existing
            .get("title")
            .and_then(Value::as_str)
            .is_some_and(|title| title.starts_with("diff • "));
        if !is_ours {
            return true;
        }
        let same_champions = existing.get("associatedChampions") == new_champions.as_ref();
        let same_maps = existing.get("associatedMaps") == new_maps.as_ref();
        !(same_champions && same_maps)
    });
    sets.push(new_set);
    collection
}

#[cfg(test)]
mod tests {
    use super::*;
    use diff_types::{ChampionId, ItemId, ItemSetBlockSetup};

    fn sample_setup() -> ItemSetSetup {
        ItemSetSetup {
            title: "diff • Yasuo ARAM Mayhem".into(),
            champion_id: ChampionId(157),
            map_ids: vec![12],
            blocks: vec![
                ItemSetBlockSetup {
                    title: "Core Build".into(),
                    item_ids: vec![ItemId(123430), ItemId(3032), ItemId(6333)],
                },
                ItemSetBlockSetup {
                    title: "Situational".into(),
                    item_ids: vec![ItemId(3153), ItemId(3031)],
                },
            ],
        }
    }

    #[test]
    fn builds_lcu_item_set_payload_with_string_item_ids() {
        let set = build_lcu_item_set(&sample_setup());
        assert_eq!(set["title"], "diff • Yasuo ARAM Mayhem");
        assert_eq!(set["associatedChampions"], json!([157]));
        assert_eq!(set["associatedMaps"], json!([12]));
        assert_eq!(set["blocks"][0]["type"], "Core Build");
        assert_eq!(set["blocks"][0]["items"][0]["id"], "123430");
        assert_eq!(set["blocks"][0]["items"][0]["count"], 1);
        let uid = set["uid"].as_str().expect("uid string");
        assert_eq!(uid.len(), 36);
        assert_eq!(uid, deterministic_item_set_uid(157, &[12]));
        assert_ne!(uid, deterministic_item_set_uid(157, &[11]));
    }

    #[test]
    fn merges_collection_replacing_only_same_champion_and_map() {
        let existing = json!({
            "accountId": 42,
            "timestamp": 1234,
            "itemSets": [
                { "title": "User ARAM Jinx", "uid": "u1", "associatedChampions": [222], "associatedMaps": [12] },
                { "title": "diff • Yasuo ARAM Mayhem", "uid": "old-yasuo", "associatedChampions": [157], "associatedMaps": [12] },
                { "title": "diff • Yasuo Ranked", "uid": "old-yasuo-sr", "associatedChampions": [157], "associatedMaps": [11] }
            ]
        });
        let merged = merge_item_set_collection(existing, build_lcu_item_set(&sample_setup()));
        assert_eq!(merged["accountId"], 42);
        assert_eq!(merged["timestamp"], 1234);
        let sets = merged["itemSets"].as_array().expect("itemSets");
        assert_eq!(sets.len(), 3);
        assert!(sets.iter().any(|set| set["title"] == "User ARAM Jinx"));
        assert!(sets.iter().any(|set| set["title"] == "diff • Yasuo Ranked"));
        let yasuo_aram: Vec<_> = sets
            .iter()
            .filter(|set| {
                set["title"] == "diff • Yasuo ARAM Mayhem" && set["associatedMaps"] == json!([12])
            })
            .collect();
        assert_eq!(yasuo_aram.len(), 1);
        assert_eq!(yasuo_aram[0]["uid"], deterministic_item_set_uid(157, &[12]));
    }

    #[test]
    fn parses_summoner_identity_number_or_string_ids() {
        let numeric = json!({ "summonerId": 123456789, "accountId": 987654321 });
        let parsed = parse_summoner_identity(&numeric).expect("numeric identity");
        assert_eq!(parsed.summoner_id, "123456789");
        assert_eq!(parsed.account_id, Some(987654321));

        let textual = json!({ "summonerId": "abc-123", "accountId": "42" });
        let parsed = parse_summoner_identity(&textual).expect("string identity");
        assert_eq!(parsed.summoner_id, "abc-123");
        assert_eq!(parsed.account_id, Some(42));
    }
}
