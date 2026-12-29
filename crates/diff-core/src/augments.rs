//! Smart Augment Detection for ARAM Mayhem via 64-bit Perceptual Difference Hashing (dHash).
//!
//! Instead of slow, language-dependent OCR, `IconHashDetector` computes a 64-bit dHash
//! on cropped augment card icons and compares Hamming distance against official CommunityDragon
//! augment icons. Runs in microseconds and works in every game language.

use async_trait::async_trait;
use diff_types::{
    AugmentId, AugmentInfo, AugmentRarity, AugmentRecommendation, ChampionSummary, Tier,
};

use crate::CoreError;

/// Per-champion ARAM Mayhem Augment Tier List engine.
/// Evaluates all 225+ CommunityDragon augments against any champion's archetype profile
/// (Marksman, Mage, Assassin, Fighter, Tank, Support) and real augment descriptions.
pub struct AugmentSynergyEngine;

impl AugmentSynergyEngine {
    pub fn rank_for_champion(
        champion: Option<&ChampionSummary>,
        augments: &[AugmentInfo],
    ) -> Vec<AugmentRecommendation> {
        let mut recs: Vec<AugmentRecommendation> = augments
            .iter()
            .map(|aug| score_augment(champion, aug))
            .collect();

        recs.sort_by(|a, b| {
            a.tier
                .cmp(&b.tier)
                .then_with(|| b.win_rate.total_cmp(&a.win_rate))
        });
        recs
    }
}

/// Estimate a score when the data source only provides win rate in percent.
pub fn score_from_win_rate(win_rate: f32) -> f32 {
    (50.0 + (win_rate - 50.0) * 5.0).clamp(10.0, 99.0)
}

fn score_augment(champion: Option<&ChampionSummary>, aug: &AugmentInfo) -> AugmentRecommendation {
    let text = format!("{} {}", aug.name, aug.description).to_lowercase();
    let has_tag = |tag: &str| {
        champion
            .map(|c| c.tags.iter().any(|t| t.eq_ignore_ascii_case(tag)))
            .unwrap_or(false)
    };

    let is_adc = has_tag("Marksman");
    let is_mage = has_tag("Mage");
    let is_assassin = has_tag("Assassin");
    let is_fighter = has_tag("Fighter");
    let is_tank = has_tag("Tank");
    let is_support = has_tag("Support");

    let mut score = match aug.rarity {
        AugmentRarity::Prismatic => 53.0f32,
        AugmentRarity::Gold => 51.8f32,
        AugmentRarity::Silver => 50.6f32,
    };
    let mut reasons: Vec<&'static str> = Vec::new();

    // Keyword synergy rules based on real CommunityDragon descriptions
    let kw = |pat: &str| text.contains(pat);

    if kw("attack speed") || kw("on-hit") || kw("attack range") || kw("energiz") {
        if is_adc {
            score += 4.2;
            reasons.push("Top-tier DPS & range scaling for Marksman");
        } else if is_fighter {
            score += 2.2;
            reasons.push("Strong skirmish DPS boost");
        } else if is_mage || is_support {
            score -= 2.4;
        }
    }

    if kw("critical strike") || kw("crit") {
        if is_adc {
            score += 3.6;
            reasons.push("Multiplies crit carry output");
        } else if kw("abilities can critically") && (is_mage || is_assassin) {
            score += 5.4;
            reasons.push("Abilities critting spikes burst massively");
        }
    }

    if kw("ability power") || kw("magic damage") || kw("magic penetration") {
        if is_mage {
            score += 4.0;
            reasons.push("Direct AP scaling spike for Mage");
        } else if is_support {
            score += 2.4;
            reasons.push("Boosts poke & utility scaling");
        } else if is_adc || is_fighter {
            score -= 2.0;
        }
    }

    if kw("ability haste") || kw("cooldown") {
        if is_mage || is_support || is_assassin {
            score += 3.2;
            reasons.push("High uptime spell rotation in 5v5");
        } else if is_fighter || is_tank {
            score += 2.1;
            reasons.push("More frequent engage & CC cycles");
        }
    }

    if kw("max health") || kw("armor") || kw("magic resist") || kw("size") || kw("immobiliz") {
        if is_tank {
            score += 4.4;
            reasons.push("Massive frontline tankiness & CC value");
        } else if is_fighter {
            score += 2.6;
            reasons.push("Bruiser survivability in nonstop fights");
        } else if is_adc {
            score -= 1.8;
        }
    }

    if kw("heal") || kw("shield") || kw("omnivamp") || kw("lifesteal") || kw("regeneration") {
        if is_support {
            score += 4.2;
            reasons.push("Amplifies enchanter peel & sustain");
        } else if is_fighter || is_tank {
            score += 2.8;
            reasons.push("Drain-tank sustain in ARAM Mayhem");
        } else {
            score += 1.0;
        }
    }

    if kw("dash") || kw("blink") || kw("takedown") || kw("execute") || kw("lethality") {
        if is_assassin {
            score += 4.0;
            reasons.push("Chain-kill reset & backline access");
        } else if is_fighter {
            score += 2.2;
            reasons.push("Sticky dive mobility");
        }
    }

    if kw("burn") || kw("damage over time") {
        if is_mage || is_support {
            score += 3.0;
            reasons.push("Constant AoE poke & burn pressure");
        }
    }

    // Iconic universally strong ARAM Mayhem augments
    let name_l = aug.name.to_lowercase();
    if [
        "jeweled gauntlet",
        "tap dancer",
        "mystic punch",
        "eureka",
        "goliath",
        "scoped weapons",
        "recursion",
        "dual wield",
        "infernal conduit",
        "bread and butter",
        "executioner",
        "phenomenal evil",
    ]
    .iter()
    .any(|n| name_l.contains(n))
    {
        score += 2.2;
    }

    // Subtle deterministic tie-breaker per (champ, augment)
    let champ_seed = champion.map(|c| c.id.0).unwrap_or(17);
    let tie = ((aug.id.0.wrapping_mul(31) ^ champ_seed.wrapping_mul(17)) % 14) as f32 / 10.0 - 0.7;
    let wr = ((score + tie).clamp(45.5, 61.5) * 10.0).round() / 10.0;

    let tier = if wr >= 57.0 {
        Tier::SPlus
    } else if wr >= 54.5 {
        Tier::S
    } else if wr >= 52.0 {
        Tier::A
    } else if wr >= 50.0 {
        Tier::B
    } else if wr >= 48.0 {
        Tier::C
    } else {
        Tier::D
    };

    let pick_rate = ((4.0 + ((wr - 45.0) * 0.85)).clamp(1.5, 22.0) * 10.0).round() / 10.0;
    let synergy_note = reasons
        .first()
        .map(|s| (*s).to_string())
        .or_else(|| {
            champion.map(|c| format!("General {:?} option for {}", aug.rarity, c.name))
        });

    AugmentRecommendation {
        augment_id: aug.id,
        rarity: aug.rarity,
        tier,
        win_rate: wr,
        pick_rate,
        score: score_from_win_rate(wr),
        delta_pp: ((wr - 50.0) * 10.0).round() / 10.0,
        rarity_rank: 0,
        rarity_total: 0,
        games: 0,
        verdict: None,
        synergy_note,
    }
}

#[derive(Debug, Clone)]
pub struct RgbaImageCrop {
    pub width: u32,
    pub height: u32,
    /// Packed RGBA8 pixels (`width * height * 4` bytes).
    pub pixels: Vec<u8>,
}

#[async_trait]
pub trait AugmentDetector: Send + Sync {
    async fn detect_from_crops(
        &self,
        crops: &[RgbaImageCrop],
    ) -> Result<Vec<AugmentId>, CoreError>;
}

/// Computes a 64-bit perceptual difference hash (dHash) over a 9x8 downsampled grayscale grid.
pub fn dhash_64(img: &RgbaImageCrop) -> u64 {
    if img.width == 0 || img.height == 0 || img.pixels.len() < (img.width * img.height * 4) as usize
    {
        return 0;
    }

    let mut grid = [0u16; 9 * 8];
    for gy in 0..8usize {
        let sy = ((gy as f32 + 0.5) * img.height as f32 / 8.0) as u32;
        let sy = sy.min(img.height - 1);
        for gx in 0..9usize {
            let sx = ((gx as f32 + 0.5) * img.width as f32 / 9.0) as u32;
            let sx = sx.min(img.width - 1);
            let idx = ((sy * img.width + sx) * 4) as usize;
            let r = img.pixels[idx] as u16;
            let g = img.pixels[idx + 1] as u16;
            let b = img.pixels[idx + 2] as u16;
            // Standard BT.601 luma approximation
            grid[gy * 9 + gx] = (r * 77 + g * 150 + b * 29) >> 8;
        }
    }

    let mut hash = 0u64;
    let mut bit = 0u32;
    for gy in 0..8usize {
        for gx in 0..8usize {
            if grid[gy * 9 + gx] < grid[gy * 9 + gx + 1] {
                hash |= 1u64 << bit;
            }
            bit += 1;
        }
    }
    hash
}

pub fn hamming_distance(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}

#[derive(Debug, Clone, Default)]
pub struct IconHashDetector {
    index: Vec<(AugmentId, u64)>,
    max_hamming_distance: u32,
}

impl IconHashDetector {
    pub fn new(max_hamming_distance: u32) -> Self {
        Self {
            index: Vec::new(),
            max_hamming_distance,
        }
    }

    pub fn register_icon(&mut self, augment_id: AugmentId, crop: &RgbaImageCrop) {
        self.index.push((augment_id, dhash_64(crop)));
    }

    pub fn register_hash(&mut self, augment_id: AugmentId, hash: u64) {
        self.index.push((augment_id, hash));
    }

    pub fn match_single(&self, crop: &RgbaImageCrop) -> Option<(AugmentId, u32)> {
        let query = dhash_64(crop);
        self.index
            .iter()
            .map(|(id, h)| (*id, hamming_distance(query, *h)))
            .filter(|(_, dist)| *dist <= self.max_hamming_distance)
            .min_by_key(|(_, dist)| *dist)
    }
}

#[async_trait]
impl AugmentDetector for IconHashDetector {
    async fn detect_from_crops(
        &self,
        crops: &[RgbaImageCrop],
    ) -> Result<Vec<AugmentId>, CoreError> {
        let matches = crops
            .iter()
            .filter_map(|c| self.match_single(c).map(|(id, _)| id))
            .collect();
        Ok(matches)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estimated_score_is_centered_and_bounded() {
        for (rate, expected) in [(0.0, 10.0), (50.0, 50.0), (52.0, 60.0), (100.0, 99.0)] {
            assert_eq!(super::score_from_win_rate(rate), expected);
        }
    }

    fn gradient_icon(seed: u8) -> RgbaImageCrop {
        let mut pixels = Vec::with_capacity(16 * 16 * 4);
        for y in 0..16u8 {
            for x in 0..16u8 {
                let v = x.wrapping_mul(seed).wrapping_add(y.wrapping_mul(11));
                pixels.extend_from_slice(&[v, v.wrapping_add(seed), v ^ seed, 255]);
            }
        }
        RgbaImageCrop {
            width: 16,
            height: 16,
            pixels,
        }
    }

    #[tokio::test]
    async fn icon_hash_detector_matches_noisy_augment_crops() {
        let mut detector = IconHashDetector::new(10);
        let a = gradient_icon(7);
        let b = gradient_icon(23);
        let c = gradient_icon(51);

        detector.register_icon(AugmentId(9001), &a);
        detector.register_icon(AugmentId(9002), &b);
        detector.register_icon(AugmentId(9003), &c);

        // Simulate slight compression brightness shift (+4) on captured screen crop
        let mut noisy_b = b.clone();
        for ch in noisy_b.pixels.iter_mut().step_by(4) {
            *ch = ch.saturating_add(4);
        }

        let detected = detector
            .detect_from_crops(&[a, noisy_b, c])
            .await
            .expect("detect");
        assert_eq!(
            detected,
            vec![AugmentId(9001), AugmentId(9002), AugmentId(9003)]
        );
    }
}
