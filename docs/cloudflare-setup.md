# Zero-cost Cloudflare backend (Pages + Functions + D1 + R2)

This guide covers the ownership, invariants and setup steps for hosting `diff`'s web profiles, Wrapped summaries and meta dataset distribution on Cloudflare's free tier.

## Ownership and boundaries

- **`site/`**: Static pages deployed to Cloudflare Pages (`index.html`, `champions-list.html`, `champion.html`, `summoner.html`, `wrapped.html`, `privacy.html`, `_headers`, `_redirects`).
- **`functions/`**: Cloudflare Pages Functions acting as the API gateway and Riot API proxy.
  - `functions/v1/health.ts` — binding health and stored row counts.
  - `functions/v1/meta/*` — ETag-cached `latest.json`, full `meta-dataset.json`, compact `tierlist.json`, and 16-way sharded `champions/:id` builds served from R2, plus token-protected publish endpoint.
  - `functions/champions/[[path]].ts` — serves `/champions` (tier list) and `/champions/:slug` (champion build).
  - `functions/v1/profile/[region]/[riotId].ts` — cached profile read from D1 (`0` Riot API calls when cached).
  - `functions/v1/profile/[region]/[riotId]/refresh.ts` — cooldown-guarded Riot API refresh storing normalized rows in D1 and gzipped Match-V5 JSON in R2.
  - `functions/v1/match/[matchId].ts` — full scoreboard loaded from R2 (with D1 fallback).
  - `functions/v1/wrapped/[year]/[region]/[riotId].ts` — yearly Wrapped aggregation computed from D1 and cached in R2.
- **`migrations/`**: Cloudflare D1 SQL migrations (`0001_initial.sql`).
- **`crates/diff-server/`**: Optional local/CI Riot Match-V5 snowball collector that generates `meta-dataset.json` for publishing into R2.

## Security and rate-limit invariants

1. **Riot API keys stay server-side**: `RIOT_API_KEY` is stored exclusively as a Cloudflare Pages Secret (or local `.dev.vars`, git-ignored). Never embed it in `site/`, `wrangler.toml`, or desktop binaries.
2. **Hot SQL + Cold R2 split**: D1 stores only compact normalized rows (`summoners`, `rank_snapshots`, `match_participants`, `champion_masteries`, `wrapped_cache`). Full Match-V5 JSON payloads are gzip-compressed and stored in R2 under `matches/{year}/{matchId}.json.gz`.
3. **Cache-first profile reads**: Opening a profile reads D1 only. Refreshing enforces a per-profile cooldown (`PROFILE_REFRESH_COOLDOWN_SEC`, default `120`s), a per-IP edge rate limit, deduplication against existing `match_id`s, and a per-refresh cap (`PROFILE_MAX_NEW_MATCHES`, default `10`).
4. **Cost guardrails**: Configure Cloudflare billing alerts immediately after attaching a payment method for R2.

## One-time Cloudflare setup

### 1. Provision D1 and R2 (free tier)

```powershell
npx wrangler login
npx wrangler d1 create diff-db
npx wrangler r2 bucket create diff-storage
```

Copy `wrangler.toml.example` to `wrangler.toml` (or bind `DB` and `STORAGE` in the Cloudflare Pages dashboard under **Settings → Bindings**) and paste the `database_id` printed by `d1 create`.

### 2. Apply D1 migrations

```powershell
# Local SQLite emulation
npx wrangler d1 migrations apply diff-db --local

# Production D1
npx wrangler d1 migrations apply diff-db --remote
```

### 3. Configure secrets

In Cloudflare Pages (**Settings → Variables and Secrets**), add encrypted secrets:

- `RIOT_API_KEY` — Riot Personal Key (later replaced with Production Key).
- `META_PUBLISH_TOKEN` — random 32+ byte secret used when uploading `meta-dataset.json`.
- `DISCORD_WEBHOOK_URL` — existing feedback webhook used by `functions/get.ts`.

For local development only, create a git-ignored `.dev.vars` file in the repository root:

```dotenv
RIOT_API_KEY=RGAPI-your-local-dev-key
META_PUBLISH_TOKEN=local-dev-publish-token
```

### 4. Verify Riot domain ownership (`riot.txt`)

Before applying for a Riot Production Key, place the verification token provided by the Riot Developer Portal in `site/riot.txt` (plain text, no extra whitespace) and verify `https://<your-domain>/riot.txt` returns `200 OK`.

## Local development

```powershell
npx wrangler pages dev site --d1 DB=diff-db --r2 STORAGE=diff-storage
```

Open:
- `http://127.0.0.1:8788/v1/health`
- `http://127.0.0.1:8788/lol/summoners/eune/ExampleName-EUNE`
- `http://127.0.0.1:8788/wrapped/2026/eune/ExampleName-EUNE`

## Publishing meta datasets from `diff-server`

```powershell
$env:RIOT_API_KEY = "RGAPI-..."
$env:RIOT_PLATFORM = "EUW1"          # or EUN1, KR, NA1
$env:RIOT_SEED_TIER = "EMERALD_PLUS" # Emerald+, Diamond+, Master+, Platinum+, HighElo
$env:RIOT_MAX_MATCHES = "500"
$env:RIOT_RATE_DELAY_MS = "1400"     # leaves headroom for live web profiles on Personal Key
cargo run --release -p diff-server -- --sync

# Upload meta-dataset.json to R2 (automatically splits tierlist.json + 16 champion shards)
Invoke-RestMethod `
  -Method Post `
  -Uri "https://getdiff.pages.dev/v1/meta/publish" `
  -Headers @{ Authorization = "Bearer $env:META_PUBLISH_TOKEN" } `
  -ContentType "application/json" `
  -InFile "meta-dataset.json"
```

## Acceptance criteria

- `GET /v1/health` reports `db: true`, `storage: true`, and `riotKeyConfigured: true`.
- `GET /lol/summoners/{region}/{name}-{tag}` renders a cached profile with `0` Riot API calls on repeat loads.
- `POST /v1/profile/{region}/{name}-{tag}/refresh` returns `429` with `retryAfterSec` during the cooldown window and skips already stored `match_id`s.
- `GET /v1/meta/latest.json` and `GET /v1/meta/dataset` return `304 Not Modified` when `If-None-Match` matches the R2 ETag.
- `GET /v1/wrapped/{year}/{region}/{name}-{tag}` aggregates stored matches and caches the summary JSON in R2.
