# Project Roadmap — TftCoaching

Personal MetaTFT replacement (Rust + GPUI). Goals: fast, alt-tab friendly, no manual data entry,
Riot-compliant (no memory reading, no screen reading/OCR, no augment/legend win rates or augment
average placements, no stored opponent data). Data: MetaTFT public JSON, cached, season-extensible.

## Done

- Meta pipeline + cache (TTL per endpoint, ETag lookups, season purge, stale fallback).
- Pages: comps (rich detail tabs), units, items, augments (tier list only), traits, recipes,
  team builder, player profile.
- Alt-tab UX: quick search (Ctrl+K), shortcuts, pin on top, remembered prefs, Alt+Q show/hide the app
  (during a match it toggles the app over the game),
  collapsible sidebar, accent-insensitive Vietnamese search, cross-links.
- ~~Coaching page~~ — removed 2026-12-10 (owner: wrong direction; match analysis now lives in the
  AI chat's `get_player_history` tool and the Player page).
- **Rename + GitHub release** (2026-12-11): app renamed TFT Comp Helper → TftCoaching (data dir auto-migrated), public repo, CI + tag-based release workflow (`scripts/release.ps1`).
- **AI chat panel** (Ctrl+L, 2026-12-10, plan `plans/261210-1949-ai-chat-sidebar/`): free chat with
  the owner's own OpenAI-compatible LLM using tools over the app's data — "3 mảnh này chơi hướng
  nào", "3-2 chọn lõi nào + ảnh", "phân tích lịch sử đấu của Tên#TAG (server)" / "của anh".
  Screenshots are pasted by the owner (no automatic
  screen reading); augment info sent to the model = description + MetaTFT curated tier only.

## Done 2026-12-10 — research extensions (plan: `plans/261210-1755-meta-research-extensions/`)

Built, wired, tests green; not yet checked visually in the running app (owner was in a game).

1. **Pinned comps + mini window** — pin exactly one comp (pinning another replaces it); Alt+W toggles a small
   always-on-top window: a horizontal strip (final board, carry items, open / unpin / hide) that
   expands into tabs Lên cấp / Trang bị / Tộc/Hệ / Số liệu. Lighter than MetaTFT's overlay.
2. **Starting components finder** — click the components you hold (e.g. BF Sword + Gloves); get
   the comps/carries that use them best, with craftable items and comp strength.
3. **Meta shift ("Biến động")** — in-patch trend (rising/falling comps, from MetaTFT daily data,
   works now) + diff vs the previous patch (app keeps one previous-patch snapshot of the same
   season; MetaTFT's API does not serve older patches). New season wipes it.

## Done — in-game mode (v0.2.x)

- When a match starts on the app's monitor, the main window is minimised and a small launcher (logo + drag grip)
  is shown instead; the pinned comp strip opens too. The logo or Alt+Q shows / hides the app over the game;
  when the match ends the previous placement is restored. Pinned strip, launcher and the app over the game can
  be dragged anywhere and the positions are remembered. The old live-board overlay is removed (module parked).

## Done 2026-12-10 — follow players

- **Theo dõi** on the Player page: follow up to 12 Riot IDs (friends, pros); a strip of cards shows
  each one's rank, last 8 placements, last LP change and last game time; click opens the profile.
  Only the Riot IDs are saved; profiles come through the 10-min cache, fetched one by one.
  Not yet checked visually (owner in a game).

## Done 2026-12-11 — item page like MetaTFT

- **Trang bị**: expanded row is now a MetaTFT-style item detail (change vs previous patch, best
  holders with place change vs their games without the item, round win by stage, stage holders,
  full holder table); list gains a "Hay cầm" column. Numbers checked against MetaTFT's own page.
  Not yet checked visually.

## Done 2026-12-11 — Mở khóa Smeech

- New page: pick champions to keep (e.g. Lucian + Bard) and emblems held → boards of ≤ 9
  champions reaching 9 non-unique traits, fewest to add first; filters for 4 / 5 costs and locked
  champions; "Mở trong Xếp đội hình". Goal parsed from the unlock data (no hardcoded set).

## Done 2026-12-11 — Đội hình của tôi

- "Đội hình" page split into tabs "Đội hình meta" / "Đội hình của tôi": saved builder teams as cards
  (units, stars, items, active traits), click opens in "Xếp đội hình", delete.
- AI chat tool `save_team_comp`: builds a board from names (star, items, row) and saves it to the
  same list. `team-planner.json` is the source of truth for saved teams (builder re-reads on change).
- "Xếp đội hình" is no longer a sidebar page: it opens as a modal (`NavTarget::OpenBuilder`) from the
  "Xếp đội hình" button on the Đội hình tab strip, saved-team cards, the palette and Mở khóa Smeech.
  Esc / Back / ✕ / scrim close it.
- Sidebar grouped like MetaTFT: Đội hình · Thống kê (Lõi, Tướng, Khám phá, Trang bị, Tộc/Hệ) ·
  Người chơi (Lịch sử đấu, Bảng xếp hạng) · Công cụ (Ghép đồ, Đồ khởi đầu, Mở khóa Smeech); Ctrl+N follows it.

## Done 2026-12-11 — Explorer builds / exact comps + AI tool

- **Khám phá**: "Bộ trang bị" (item sets of the first unit, click = pin the set) and "Đội hình đầy đủ" (exact boards of 6-11 units
  with traits), like MetaTFT Explorer's Builds / Comps tabs (same `tft-explorer-api` endpoints).
- **AI chat**: `explore_combination` tool — the model can query any combination (off-meta comps, "X with Y", best build, level).
- **Khám phá "Phân tích thêm"**: +1 Tộc hệ / Server / Rank splits (one fetched at a time, ×popularity vs overall); AI tool arg `breakdown`.
- Not yet (MetaTFT has them): Levels breakdown, Place Change column, unit item-count filter, exclusions.

## Done 2026-12-11 — comps data filters like MetaTFT

- Patch filter fixed (`patch=19.1&b_patch=b`; before, `patch=19.1b` was ignored = always current data).
- Rank = checkbox list of any ranks (incl. unknown) with emblems + game counts; Số ngày 1-7; counts on every choice.
- "Tình huống" = MetaTFT's Situational rule (augment-named or emblem comps), not "pick rate < 30% of mean".
- Double Up sends no rank. No snapshot format bump (keeps saved filter + previous-patch baseline): old caches load, old rank floors convert, the new "Tình huống" flags arrive with the next refresh.

## Done 2026-12-14 — Khám phá rebuilt like MetaTFT's Data Explorer

- Fixed: wheel scrolled an inner table and the page at once, and all tables shared one scroll position. The page is now the only scroll area.
- One search box + a card per condition, results row, 10 tabs of full-width tables with min games / name / cost / item kind filters.
- Place Change = with vs without; Unit Delta column; frequency bars. Not yet (MetaTFT has them): Collab tab, +1 Traits column on comps, "No items" row, popular filters.

## Done 2026-12-14 — match detail round by round (gap vs MetaTFT's app)

- **Lịch sử đấu**: matches played with MetaTFT's app running get 3 more tabs — Tổng kết, Dòng thời gian, Chi tiết vòng — and round notes in "Phân tích". Other matches look as before.
- Owner decision: opponents' boards per round are shown (post-game, cache only). Augments and win chance in the same data stay unread.
- Roll count differs from MetaTFT on purpose: it also counts the free shop of each round.
- The AI chat reads the rounds too (`get_match_rounds`). Not yet: shop analysis (roll luck).

## Backlog (ideas, not scheduled)

4. **Own stats** — covered by the Player page + AI chat analysis.
5. **Levelling / roll guide** per comp (only if comp details expose it — verify API first).
6. **Tray + compact mode**: hide to tray, Alt+Q restores (Alt+Q already shows / hides the app); narrow vertical layout for a 2nd screen.
7. **Compare 2–3 comps** side by side: top 4, contested units, shared items/traits.
8. **Personal notes** per comp (optional).

## Parked

- **In-game live board / overlay** via Overwolf GEP (the old overlay window is removed; `overlay_window.rs` is
  parked and unused) — needs an approved Overwolf developer account
  (`OW_CLI_EMAIL` / `OW_CLI_API_KEY`) and Riot third-party approval. Bridge code is ready
  (`ow-electron-bridge/`). See `deployment-guide.md`.

## Never (compliance)

- Augment / legend win rates, augment average placement; automatic OCR or screen reading (a
  screenshot the owner pastes into the chat is fine); memory reading; storing other players' data
  (looking up a public MetaTFT profile on request is fine, nothing is kept beyond the HTTP cache;
  a followed Riot ID is just a bookmark — no match data is saved for it).
