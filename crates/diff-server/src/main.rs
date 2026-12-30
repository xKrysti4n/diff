//! Optional `diff-server` backend (`axum` + SQLite + Riot Match-V5 Collector) sharing `diff-types`.
//!
//! Usage:
//! - Run HTTP server: `cargo run -p diff-server`
//! - Run one-shot Riot API sync & export `meta-dataset.json`:
//!   `RIOT_API_KEY=RGAPI-... cargo run -p diff-server -- --sync`
//! - Run one-shot Tencent 101 Summoner's Rift sync & export `meta-dataset.json`:
//!   `cargo run -p diff-server -- --sync-tencent`

mod aggregator;
mod opgg;
mod riot_collector;
mod riot_models;
mod tencent_collector;
mod tencent_models;

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use anyhow::Result;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use diff_core::{LocalJsonMetaProvider, MetaDataProvider};
use diff_types::{
    AugmentRecommendation, ChampionBuild, ChampionId, GameMode, MetaSnapshot, Role, TierListEntry,
    TierListFilter, build_key,
};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;
use tracing::{info, warn};

use crate::aggregator::aggregate_from_db;
use crate::riot_collector::{RiotCollector, SyncOptions, SyncReport};
use crate::riot_models::SeedBracket;
use crate::tencent_collector::{TencentCollector, TencentSyncOptions};
use crate::tencent_models::{aggregate_tencent_from_db, init_schema as init_tencent_schema};

struct ServerState {
    fallback: LocalJsonMetaProvider,
    snapshot: RwLock<MetaSnapshot>,
    db: Mutex<Connection>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HealthResponse {
    status: &'static str,
    patch: String,
    stored_matches: i64,
    aggregated_builds: usize,
}

#[derive(Deserialize)]
struct BuildQuery {
    mode: Option<String>,
    role: Option<String>,
}

#[derive(Deserialize)]
struct AugmentQuery {
    champion_id: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SyncRequest {
    platform: Option<String>,
    queue_id: Option<u32>,
    max_matches: Option<u32>,
    seed_tier: Option<String>,
    reseed: Option<bool>,
    fetch_timelines: Option<bool>,
}

fn init_db(path: &str) -> Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS match_samples (
            match_id TEXT PRIMARY KEY,
            patch TEXT NOT NULL,
            queue_id INTEGER NOT NULL,
            payload_json TEXT NOT NULL,
            ingested_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS match_timelines (
            match_id TEXT PRIMARY KEY,
            payload_json TEXT NOT NULL,
            ingested_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS puuid_queue (
            puuid TEXT PRIMARY KEY,
            platform TEXT NOT NULL,
            crawled INTEGER NOT NULL DEFAULT 0
        );",
    )?;
    init_tencent_schema(&conn)?;
    Ok(conn)
}

fn load_snapshot(conn: &Connection) -> Result<MetaSnapshot> {
    if let Some(snapshot) = aggregate_tencent_from_db(conn)?
        && (!snapshot.tier_lists.is_empty() || !snapshot.builds.is_empty())
    {
        return Ok(snapshot);
    }
    aggregate_from_db(conn)
}

async fn health(State(state): State<Arc<ServerState>>) -> Json<HealthResponse> {
    let count: i64 = state
        .db
        .lock()
        .ok()
        .and_then(|conn| {
            conn.query_row("SELECT COUNT(*) FROM match_samples", [], |r| r.get(0))
                .ok()
        })
        .unwrap_or(0);
    let snap = state.snapshot.read().await;

    Json(HealthResponse {
        status: "ok",
        patch: if snap.patch.is_empty() {
            "15.24.1".into()
        } else {
            snap.patch.clone()
        },
        stored_matches: count,
        aggregated_builds: snap.builds.len(),
    })
}

async fn tier_list(
    State(state): State<Arc<ServerState>>,
    Json(filter): Json<TierListFilter>,
) -> Result<Json<Vec<TierListEntry>>, StatusCode> {
    let snap = state.snapshot.read().await;
    if let Some(entries) = snap.tier_lists.get(&filter.mode)
        && !entries.is_empty()
    {
        let filtered: Vec<TierListEntry> = entries
            .iter()
            .filter(|e| match filter.role {
                Some(r) if matches!(filter.mode, GameMode::RankedSolo | GameMode::Normal) => {
                    e.role == Some(r)
                }
                _ => true,
            })
            .cloned()
            .collect();
        return Ok(Json(filtered));
    }
    drop(snap);

    state
        .fallback
        .get_tier_list(&filter)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn champion_build(
    State(state): State<Arc<ServerState>>,
    Path(id): Path<u32>,
    Query(q): Query<BuildQuery>,
) -> Result<Json<ChampionBuild>, StatusCode> {
    let mode = match q.mode.as_deref().unwrap_or("RankedSolo") {
        "Aram" | "aram" => GameMode::Aram,
        "AramMayhem" | "aramMayhem" => GameMode::AramMayhem,
        "Arena" | "arena" => GameMode::Arena,
        "Normal" | "normal" => GameMode::Normal,
        _ => GameMode::RankedSolo,
    };
    let role = match q.role.as_deref() {
        Some("Top" | "top") => Some(Role::Top),
        Some("Jungle" | "jungle") => Some(Role::Jungle),
        Some("Mid" | "mid") => Some(Role::Mid),
        Some("Adc" | "adc") => Some(Role::Adc),
        Some("Support" | "support") => Some(Role::Support),
        _ => None,
    };

    let snap = state.snapshot.read().await;
    if let Some(build) = snap.builds.get(&build_key(mode, ChampionId(id), role)) {
        return Ok(Json(build.clone()));
    }
    if role.is_none()
        && let Some(build) = snap
            .builds
            .values()
            .find(|b| b.mode == mode && b.champion_id == ChampionId(id))
    {
        return Ok(Json(build.clone()));
    }
    let patch = if snap.patch.is_empty() {
        "15.24.1".to_string()
    } else {
        snap.patch.clone()
    };
    drop(snap);

    state
        .fallback
        .get_champion_build(ChampionId(id), mode, role, &patch)
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn augments(
    State(state): State<Arc<ServerState>>,
    Query(q): Query<AugmentQuery>,
) -> Result<Json<Vec<AugmentRecommendation>>, StatusCode> {
    let snap = state.snapshot.read().await;
    if !snap.global_augments.is_empty() && q.champion_id.is_none() {
        return Ok(Json(snap.global_augments.clone()));
    }
    drop(snap);

    state
        .fallback
        .get_augment_tier_list(q.champion_id.map(ChampionId))
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn trigger_sync(
    State(state): State<Arc<ServerState>>,
    Json(req): Json<SyncRequest>,
) -> Result<Json<SyncReport>, (StatusCode, String)> {
    let api_key = std::env::var("RIOT_API_KEY").map_err(|_| {
        (
            StatusCode::BAD_REQUEST,
            "RIOT_API_KEY environment variable is not set".into(),
        )
    })?;
    let rate_ms: u64 = std::env::var("RIOT_RATE_DELAY_MS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1250);

    let collector = RiotCollector::new(&api_key, rate_ms)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let sync_opts = SyncOptions {
        platform: req.platform.unwrap_or_else(|| "EUW1".into()),
        queue_id: req.queue_id.unwrap_or(420),
        max_matches: req.max_matches.unwrap_or(40),
        bracket: req
            .seed_tier
            .as_deref()
            .map(SeedBracket::from_str_lossy)
            .unwrap_or_default(),
        force_reseed: req.reseed.unwrap_or(false),
        fetch_timelines: req.fetch_timelines.unwrap_or(true),
    };

    let report = collector
        .sync_matches(&state.db, &sync_opts)
        .await
        .map_err(|e| (StatusCode::BAD_GATEWAY, e.to_string()))?;

    let next_snap = {
        state
            .db
            .lock()
            .ok()
            .and_then(|conn| load_snapshot(&conn).ok())
    };
    if let Some(snap) = next_snap {
        *state.snapshot.write().await = snap;
    }

    Ok(Json(report))
}

async fn export_snapshot(State(state): State<Arc<ServerState>>) -> Json<MetaSnapshot> {
    Json(state.snapshot.read().await.clone())
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "diff_server=info".into()),
        )
        .init();

    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--sync-opgg") {
        return opgg::sync().await;
    }
    let db_path = std::env::var("DIFF_SERVER_DB").unwrap_or_else(|_| "diff-server.db".into());
    let db = init_db(&db_path)?;
    let initial_snap = load_snapshot(&db).unwrap_or_default();

    if args.iter().any(|a| a == "--export") {
        let snapshot = load_snapshot(&db)?;
        std::fs::write(
            "meta-dataset.json",
            serde_json::to_string_pretty(&snapshot)?,
        )?;
        info!(
            builds = snapshot.builds.len(),
            matches = snapshot.total_matches,
            "Exported meta-dataset.json from SQLite"
        );
        return Ok(());
    }
    if args.iter().any(|a| a == "--sync-timelines") {
        let api_key = std::env::var("RIOT_API_KEY")
            .expect("Set RIOT_API_KEY env var before running `diff-server --sync-timelines`");
        let platform = std::env::var("RIOT_PLATFORM").unwrap_or_else(|_| "EUW1".into());
        let max_timelines: u32 = std::env::var("RIOT_MAX_TIMELINES")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(200);
        let rate_ms: u64 = std::env::var("RIOT_RATE_DELAY_MS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(1250);

        let db_mutex = Mutex::new(db);
        let collector = RiotCollector::new(&api_key, rate_ms)?;
        let fetched = collector
            .sync_missing_timelines(&db_mutex, &platform, max_timelines)
            .await?;
        info!(fetched, "Timeline backfill complete");

        let conn = db_mutex.lock().unwrap();
        let snap = load_snapshot(&conn)?;
        std::fs::write("meta-dataset.json", serde_json::to_string_pretty(&snap)?)?;
        info!(
            builds = snap.builds.len(),
            matches = snap.total_matches,
            "Exported meta-dataset.json with timeline analytics"
        );
        return Ok(());
    }
    if args.iter().any(|a| a == "--sync" || a == "--crawl") {
        let api_key = std::env::var("RIOT_API_KEY")
            .expect("Set RIOT_API_KEY env var before running `diff-server --sync`");
        let platform = std::env::var("RIOT_PLATFORM").unwrap_or_else(|_| "EUW1".into());
        let queue_id: u32 = std::env::var("RIOT_QUEUE_ID")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(420);
        let max_matches: u32 = std::env::var("RIOT_MAX_MATCHES")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(150);
        let rate_ms: u64 = std::env::var("RIOT_RATE_DELAY_MS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(1250);
        let bracket = std::env::var("RIOT_SEED_TIER")
            .ok()
            .map(|s| SeedBracket::from_str_lossy(&s))
            .unwrap_or_default();
        let force_reseed = args.iter().any(|a| a == "--reseed")
            || matches!(
                std::env::var("RIOT_RESEED").as_deref(),
                Ok("1" | "true" | "TRUE")
            );
        let fetch_timelines = !matches!(
            std::env::var("RIOT_SKIP_TIMELINES").as_deref(),
            Ok("1" | "true" | "TRUE")
        );

        let db_mutex = Mutex::new(db);
        let collector = RiotCollector::new(&api_key, rate_ms)?;
        if let Ok(seed_id) = std::env::var("RIOT_SEED_RIOT_ID")
            && !seed_id.trim().is_empty()
        {
            collector
                .seed_by_riot_id(&db_mutex, &platform, &seed_id)
                .await?;
        }
        let sync_opts = SyncOptions {
            platform: platform.clone(),
            queue_id,
            max_matches,
            bracket,
            force_reseed,
            fetch_timelines,
        };
        let report = collector.sync_matches(&db_mutex, &sync_opts).await?;
        info!(?report, "CLI Riot Match-V5 snowball sync complete");

        let conn = db_mutex.lock().unwrap();
        let snap = load_snapshot(&conn)?;
        std::fs::write("meta-dataset.json", serde_json::to_string_pretty(&snap)?)?;
        info!(
            builds = snap.builds.len(),
            matches = snap.total_matches,
            "Exported meta-dataset.json"
        );

        // Print compact Top-15 Ranked Solo summary for direct comparison against OP.GG
        if let Some(ranked) = snap.tier_lists.get(&GameMode::RankedSolo) {
            println!(
                "\n=== diff-server Ranked Solo Top 15 (Patch {}, {} matches) ===",
                snap.patch, snap.total_matches
            );
            println!(
                "{:<6} {:<10} {:<8} {:>7} {:>7} {:>7}",
                "Tier", "ChampID", "Role", "WR%", "PR%", "Games"
            );
            for e in ranked.iter().take(15) {
                println!(
                    "{:<6} {:<10} {:<8} {:>6.1}% {:>6.1}% {:>7}",
                    format!("{:?}", e.tier),
                    e.champion_id.0,
                    format!("{:?}", e.role),
                    e.win_rate,
                    e.pick_rate,
                    e.matches
                );
            }
        }
        return Ok(());
    }
    if args.iter().any(|a| a == "--sync-tencent") {
        let patch = std::env::var("TENCENT_PATCH")
            .ok()
            .filter(|value| !value.trim().is_empty());
        let rank_tier: u32 = std::env::var("TENCENT_TIER")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(26);
        let rate_ms: u64 = std::env::var("TENCENT_RATE_DELAY_MS")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(500);

        let db_mutex = Mutex::new(db);
        let collector = TencentCollector::new(rate_ms)?;
        let opts = TencentSyncOptions {
            patch,
            rank_tier,
            build_tier: 255,
        };
        let report = collector.sync(&db_mutex, &opts).await?;
        info!(?report, "Tencent 101 Summoner's Rift sync complete");

        let conn = db_mutex.lock().unwrap();
        let snap = load_snapshot(&conn)?;
        std::fs::write("meta-dataset.json", serde_json::to_string_pretty(&snap)?)?;
        info!(
            patch = %snap.patch,
            builds = snap.builds.len(),
            matches = snap.total_matches,
            "Exported meta-dataset.json from Tencent 101 data"
        );
        return Ok(());
    }

    let port: u16 = std::env::var("DIFF_SERVER_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(3080);

    if initial_snap.total_matches == 0 && initial_snap.builds.is_empty() {
        warn!(
            "SQLite meta store is empty — serving fallback data until /v1/sync, --sync or --sync-tencent is run"
        );
    } else {
        info!(
            matches = initial_snap.total_matches,
            builds = initial_snap.builds.len(),
            "Loaded aggregated meta snapshot from SQLite"
        );
    }

    let state = Arc::new(ServerState {
        fallback: LocalJsonMetaProvider::new(),
        snapshot: RwLock::new(initial_snap),
        db: Mutex::new(db),
    });

    let app = Router::new()
        .route("/health", get(health))
        .route("/v1/tierlist", post(tier_list))
        .route("/v1/champions/{id}/build", get(champion_build))
        .route("/v1/augments", get(augments))
        .route("/v1/sync", post(trigger_sync))
        .route("/v1/export", get(export_snapshot))
        .with_state(state);

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    info!(%addr, db = %db_path, "diff-server listening");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
