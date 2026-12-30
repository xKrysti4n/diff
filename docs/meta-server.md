# Meta server

The desktop uses the hosted dataset at `https://getdiff.pages.dev` by default. Local data covers unavailable entries. To use your own HTTP endpoint, set **Settings → Remote Meta Server URL**.

The optional [diff-server](../crates/diff-server) owns HTTP aggregation and SQLite storage. Start it from the workspace root with the pinned Rust toolchain.

```powershell
cargo run --locked -p diff-server
```

## One-shot exports

Choose one command. Each writes `meta-dataset.json`. Keep a copy of any dataset you need to preserve. For Riot Match-V5, supply `RIOT_API_KEY` through your local environment and keep it out of logs and version control.

```powershell
# Riot Match-V5
cargo run --locked -p diff-server -- --sync

# Tencent 101, Summoner's Rift
cargo run --locked -p diff-server -- --sync-tencent
```

Check the output patch, modes and champion coverage before using the dataset. Exporting a file does not deploy it to the hosted endpoint.

## OP.GG export

```powershell
# Standalone OP.GG export (EUW, Emerald+ Ranked Solo/Duo by default)
$env:OPGG_MODE = "both" # ranked, aram or both
cargo run --locked -p diff-server -- --sync-opgg
```

The OP.GG collector reads [public OP.GG pages](https://op.gg/lol/champions) sequentially with a two-second pause between requests. Set `OPGG_REGION` (default `euw`) and `OPGG_TIER` (default `emerald_plus`, ranked only). ARAM uses all ranks. Set `$env:OPGG_CHAMPION = "ahri"` for a small export to `opgg-sample.json`. Clear it with `Remove-Item Env:OPGG_CHAMPION` before a full run.

A full run replaces `meta-dataset.json` with only the requested modes. It requires a consistent patch and at least 90% build coverage per mode. SQLite, `--export` and the self-hosted HTTP server are independent of this file. Missing game counts and the unknown number of unique matches are encoded as zero. Matchup deltas use the same-role expected win rate. See [OP.GG usage guidance](https://help.op.gg/hc/en-us/articles/31091405109401-Can-I-use-OP-GG-data) and retain attribution when using these statistics.
