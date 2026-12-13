# TftCoaching

Personal desktop helper for **Teamfight Tactics** (Windows, Rust + GPUI). Meta comps, units, items,
augment tier list, traits, team builder, player profiles, pinned-comp mini window and an AI chat
that answers with the app's own data (your own OpenAI-compatible LLM key).

Riot-compliant by design: no memory reading, no screen reading/OCR, no augment win rates, no stored
opponent data. Meta data comes from MetaTFT's public JSON, cached locally.

## Download

From [Releases](../../releases/latest):

- **`TftCoaching-vX.Y.Z-portable.exe`** — one file, just run it. Champion/item/trait/augment icons
  are embedded, so the first start shows them at once (icons of a newer patch download as usual).
- `TftCoaching-vX.Y.Z-windows-x64.zip` — the same exe plus the Overwolf bridges (live board) and
  this README.

Each asset has a `.sha256` next to it.

**Updates:** the app checks GitHub for a newer release when it starts (at most every 6 hours) and
shows a banner "Có bản vX.Y.Z" — *Cập nhật* downloads the portable exe, checks its SHA-256,
replaces the running exe and restarts. Cài đặt → Dữ liệu → Cập nhật turns the automatic check
off or checks now. The exe's folder must be writable (not `Program Files`).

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

Run from a clean `main` that equals `origin/main` (needs `gh auth login`). The script bumps the
workspace version, runs the tests, commits, tags `v0.2.0`, pushes `main` + tag atomically, then builds
locally with the icons embedded (`scripts/package-release.ps1`, separate target dir), and publishes
the GitHub Release (draft with the 4 assets, then published). It is the only publisher: GitHub
Actions never creates or edits a release (`release.yml` is a manual build check).

## Layout

| Path | What |
| --- | --- |
| `crates/tft-core` | Data: MetaTFT client + cache, icons, stores, LLM chat tools |
| `crates/tft-app` | GPUI desktop app (binary `TftCoaching`) |
| `overwolf-bridge/`, `ow-electron-bridge/` | Optional bridges forwarding your own board via Overwolf GEP |
| `docs/` | Architecture, roadmap, run & release guide |

Not affiliated with Riot Games or MetaTFT.
