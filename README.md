# TftCoaching

Personal desktop helper for **Teamfight Tactics** (Windows, Rust + GPUI). Meta comps, units, items,
augment tier list, traits, team builder, player profiles, pinned-comp mini window and an AI chat
that answers with the app's own data (your own OpenAI-compatible LLM key).

Riot-compliant by design: no memory reading, no screen reading/OCR, no augment win rates, no stored
opponent data. Meta data comes from MetaTFT's public JSON, cached locally.

## Download

Get the latest `TftCoaching-vX.Y.Z-windows-x64.zip` from
[Releases](../../releases/latest), unzip, run `TftCoaching.exe`.
Data and settings live in `%APPDATA%\TftCoaching` (an old `%APPDATA%\TftCompHelper` folder is moved
there on first start).

## Build from source

```powershell
cargo build --release -p tft-app
.\target\release\TftCoaching.exe
```

Live in-game board (optional) needs one of the Overwolf bridges — see
[docs/deployment-guide.md](docs/deployment-guide.md).

## Release

```powershell
.\scripts\release.ps1 0.2.0
```

Bumps the workspace version, runs tests, commits, tags `v0.2.0` and pushes. The tag triggers
`.github/workflows/release.yml` (test → release build → zip → GitHub Release with notes).

## Layout

| Path | What |
| --- | --- |
| `crates/tft-core` | Data: MetaTFT client + cache, icons, stores, LLM chat tools |
| `crates/tft-app` | GPUI desktop app (binary `TftCoaching`) |
| `overwolf-bridge/`, `ow-electron-bridge/` | Optional bridges forwarding your own board via Overwolf GEP |
| `docs/` | Architecture, roadmap, run & release guide |

Not affiliated with Riot Games or MetaTFT.
