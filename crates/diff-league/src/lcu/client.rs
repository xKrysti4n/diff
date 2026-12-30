use std::time::Duration;

use diff_types::{ChampionId, ItemSetSetup, RunePageSetup, SummonerSpellId};
use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderValue};
use serde_json::{Value, json};
use tracing::info;

use crate::LeagueError;
use crate::lcu::item_sets::{
    build_lcu_item_set, merge_item_set_collection, parse_summoner_identity,
};
use crate::lcu::lockfile::LockfileInfo;
use crate::lcu::models::{
    LcuActionPatch, LcuChampSelectSession, LcuCreateRunePage, LcuGameflowSession,
    LcuMySelectionPatch, LcuRunePage,
};

#[derive(Clone)]
pub struct LcuClient {
    info: LockfileInfo,
    http: reqwest::Client,
}

impl LcuClient {
    pub fn new(info: LockfileInfo) -> Result<Self, LeagueError> {
        let mut headers = HeaderMap::new();
        let auth = HeaderValue::from_str(&info.basic_auth_header())
            .map_err(|e| LeagueError::InvalidLockfile(e.to_string()))?;
        headers.insert(AUTHORIZATION, auth);

        // LCU serves a self-signed certificate exclusively on loopback 127.0.0.1.
        let http = reqwest::Client::builder()
            .danger_accept_invalid_certs(true)
            .default_headers(headers)
            .timeout(Duration::from_secs(5))
            .build()?;

        Ok(Self { info, http })
    }

    pub fn info(&self) -> &LockfileInfo {
        &self.info
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.info.base_url(), path)
    }

    pub async fn get_gameflow_phase(&self) -> Result<String, LeagueError> {
        let resp = self
            .http
            .get(self.url("/lol-gameflow/v1/gameflow-phase"))
            .send()
            .await?;
        let status = resp.status();
        if !status.is_success() {
            return Err(LeagueError::Api {
                status: status.as_u16(),
                body: resp.text().await.unwrap_or_default(),
            });
        }
        Ok(resp.json::<String>().await?)
    }

    pub async fn get_gameflow_session(&self) -> Result<LcuGameflowSession, LeagueError> {
        let resp = self
            .http
            .get(self.url("/lol-gameflow/v1/session"))
            .send()
            .await?;
        let status = resp.status();
        if !status.is_success() {
            return Err(LeagueError::Api {
                status: status.as_u16(),
                body: resp.text().await.unwrap_or_default(),
            });
        }
        Ok(resp.json::<LcuGameflowSession>().await?)
    }

    pub async fn get_champ_select_session(&self) -> Result<LcuChampSelectSession, LeagueError> {
        let resp = self
            .http
            .get(self.url("/lol-champ-select/v1/session"))
            .send()
            .await?;
        let status = resp.status();
        if !status.is_success() {
            return Err(LeagueError::Api {
                status: status.as_u16(),
                body: resp.text().await.unwrap_or_default(),
            });
        }
        Ok(resp.json::<LcuChampSelectSession>().await?)
    }

    pub async fn import_rune_page(&self, runes: &RunePageSetup) -> Result<String, LeagueError> {
        let pages_resp = self
            .http
            .get(self.url("/lol-perks/v1/pages"))
            .send()
            .await?;
        if !pages_resp.status().is_success() {
            return Err(LeagueError::Api {
                status: pages_resp.status().as_u16(),
                body: pages_resp.text().await.unwrap_or_default(),
            });
        }
        let pages: Vec<LcuRunePage> = pages_resp.json().await?;

        // Prefer replacing an existing `diff •` page; otherwise replace the active editable page
        let page_to_delete = pages
            .iter()
            .find(|p| p.is_deletable && p.name.starts_with("diff •"))
            .or_else(|| {
                pages
                    .iter()
                    .find(|p| p.is_deletable && p.is_editable && p.current)
            })
            .or_else(|| pages.iter().find(|p| p.is_deletable && p.is_editable));

        if let Some(target) = page_to_delete {
            let _ = self
                .http
                .delete(self.url(&format!("/lol-perks/v1/pages/{}", target.id)))
                .send()
                .await;
        }

        let payload = LcuCreateRunePage {
            name: runes.name.clone(),
            primary_style_id: runes.primary_style_id,
            sub_style_id: runes.sub_style_id,
            selected_perk_ids: runes.selected_perk_ids.iter().map(|r| r.0).collect(),
            current: true,
        };

        let create_resp = self
            .http
            .post(self.url("/lol-perks/v1/pages"))
            .json(&payload)
            .send()
            .await?;

        if !create_resp.status().is_success() {
            return Err(LeagueError::Api {
                status: create_resp.status().as_u16(),
                body: create_resp.text().await.unwrap_or_default(),
            });
        }

        info!(page = %runes.name, "Imported rune page via LCU API");
        Ok(format!("Imported \"{}\" into League Client", runes.name))
    }

    pub async fn import_summoner_spells(
        &self,
        spells: [SummonerSpellId; 2],
    ) -> Result<String, LeagueError> {
        let payload = LcuMySelectionPatch {
            spell1_id: spells[0].0,
            spell2_id: spells[1].0,
        };

        let resp = self
            .http
            .patch(self.url("/lol-champ-select/v1/session/my-selection"))
            .json(&payload)
            .send()
            .await?;

        if !resp.status().is_success() {
            return Err(LeagueError::Api {
                status: resp.status().as_u16(),
                body: resp.text().await.unwrap_or_default(),
            });
        }

        info!(
            spell1 = spells[0].0,
            spell2 = spells[1].0,
            "Updated summoner spells via LCU API"
        );
        Ok("Updated Summoner Spells in Champ Select".into())
    }

    pub async fn import_item_set(&self, setup: &ItemSetSetup) -> Result<String, LeagueError> {
        let summoner_resp = self
            .http
            .get(self.url("/lol-summoner/v1/current-summoner"))
            .send()
            .await?;
        let status = summoner_resp.status();
        if !status.is_success() {
            return Err(LeagueError::Api {
                status: status.as_u16(),
                body: summoner_resp.text().await.unwrap_or_default(),
            });
        }
        let summoner: Value = summoner_resp.json().await?;
        let identity = parse_summoner_identity(&summoner).ok_or_else(|| LeagueError::Api {
            status: status.as_u16(),
            body: "summonerId missing in current-summoner response".into(),
        })?;

        let sets_url = self.url(&format!(
            "/lol-item-sets/v1/item-sets/{}/sets",
            identity.summoner_id
        ));
        let get_resp = self.http.get(&sets_url).send().await?;
        let collection: Value = if get_resp.status().is_success() {
            get_resp.json().await?
        } else if get_resp.status().as_u16() == 404 {
            json!({
                "accountId": identity.account_id.unwrap_or(0),
                "itemSets": [],
                "timestamp": 0
            })
        } else {
            return Err(LeagueError::Api {
                status: get_resp.status().as_u16(),
                body: get_resp.text().await.unwrap_or_default(),
            });
        };

        let payload = merge_item_set_collection(collection, build_lcu_item_set(setup));
        let put_resp = self.http.put(&sets_url).json(&payload).send().await?;
        if !put_resp.status().is_success() {
            return Err(LeagueError::Api {
                status: put_resp.status().as_u16(),
                body: put_resp.text().await.unwrap_or_default(),
            });
        }
        info!(
            title = %setup.title,
            champion_id = setup.champion_id.0,
            "Imported item set via LCU API"
        );
        Ok(format!(
            "Imported \"{}\" item set into League Client",
            setup.title
        ))
    }

    pub async fn champ_select_action(
        &self,
        action_id: i64,
        champion_id: ChampionId,
        complete: bool,
    ) -> Result<String, LeagueError> {
        let payload = LcuActionPatch {
            champion_id: champion_id.0,
            completed: complete,
        };
        let resp = self
            .http
            .patch(self.url(&format!("/lol-champ-select/v1/session/actions/{action_id}")))
            .json(&payload)
            .send()
            .await?;

        if !resp.status().is_success() {
            return Err(LeagueError::Api {
                status: resp.status().as_u16(),
                body: resp.text().await.unwrap_or_default(),
            });
        }

        info!(
            action_id,
            champion_id = champion_id.0,
            complete,
            "Executed Champ Select action via LCU API"
        );
        Ok(if complete {
            "Confirmed selection in Champ Select".into()
        } else {
            "Hovered selection in Champ Select".into()
        })
    }

    pub async fn bench_swap(&self, champion_id: ChampionId) -> Result<String, LeagueError> {
        let resp = self
            .http
            .post(self.url(&format!(
                "/lol-champ-select/v1/session/bench/swap/{}",
                champion_id.0
            )))
            .send()
            .await?;

        if !resp.status().is_success() {
            return Err(LeagueError::Api {
                status: resp.status().as_u16(),
                body: resp.text().await.unwrap_or_default(),
            });
        }

        info!(
            champion_id = champion_id.0,
            "Swapped bench champion via LCU API"
        );
        Ok("Swapped with bench champion".into())
    }
}
