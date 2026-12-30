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
