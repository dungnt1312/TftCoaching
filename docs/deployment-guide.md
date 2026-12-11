# TftCoaching — Run & setup

## Desktop app

```powershell
cd TftCoaching
cargo build --release -p tft-app
.\target\release\TftCoaching.exe
```

First start downloads the meta (~2 s) and ~650 icons (once, cached in `%APPDATA%\TftCoaching`).

## Live board — option A: Overwolf Electron bridge (no Overwolf client, like MetaTFT Standalone)

`ow-electron-bridge/` is a headless ow-electron app using the bundled GEP package. Unsigned apps
only get GEP in **Dev Mode**, which needs an Overwolf Developer Console account
(console.overwolf.com, approved by Overwolf DevRel) and an API key (Profile → API Keys).

1. Set your own credentials once (you type them; they are never stored in the project):
   ```powershell
   setx OW_CLI_EMAIL "<console email>"
   setx OW_CLI_API_KEY "<api key>"
   ```
   (or a dev token: `setx OW_DEV_KEY "<token>"`), then open a new terminal.
2. Start the desktop app, then:
   ```powershell
   cd ow-electron-bridge
   npm install
   npm start
   ```
3. `ow-electron-bridge\bridge.log` shows `package ready gep` → `game-detected` → `features set`.
   Without credentials the Overwolf log (`%APPDATA%\ow-electron\<id>\logs\owpm.log`) says
   "Dev mode missing credentials" and GEP does not load.

## Live board — option B: Overwolf Native bridge (needs the Overwolf client)

1. Install Overwolf and enable developer mode (an Overwolf developer account may need whitelisting
   to load unpacked apps).
2. Overwolf → Settings → Development options (Packages) → **Load unpacked extension** →
   `overwolf-bridge\` (in this repo).
3. Start the desktop app, then TFT. The bridge starts with TFT (game id 28164) and posts updates to
   `http://127.0.0.1:47811/gep`; the "Trong trận" page shows "Đang nhận dữ liệu từ Overwolf".
4. Play TFT in **borderless / windowed** mode and press **Alt+Q** for the overlay.

Try without a match: "Trong trận" → "Thử với bàn cờ mẫu".

## Troubleshooting

- "Lỗi tải dữ liệu …định dạng…": MetaTFT changed an endpoint — the app keeps the cached data; fix the
  matching struct in `crates/tft-core/src/metatft_raw_*.rs`.
- Alt+Q does nothing: another program owns the hotkey (log line at start); use the header button.
- Bridge port busy: another instance is running (single port 47811).

## Release (GitHub)

Repo: GitHub `TftCoaching` (public). Workflows in `.github/workflows/`:

- `ci.yml` — build + test on push to `main` and on PRs (windows-latest).
- `release.yml` — on tag `vX.Y.Z`: checks tag == `Cargo.toml` version, tests, `cargo build --release`,
  prefetches all meta icons (`tft-core/examples/prefetch_icons.rs`), zips `TftCoaching.exe` + `icons/` (copied into the cache on first start, so no letter placeholders) + both bridges + README as `TftCoaching-vX.Y.Z-windows-x64.zip` (+ `.sha256`)
  and publishes a GitHub Release with generated notes. Also runnable by hand (artifact only).

Cut a release from a clean `main`:

```powershell
.\scripts\release.ps1 0.2.0   # bump version, test, commit, tag v0.2.0, push
gh run watch                  # follow the release build
```
