# TftCoaching — System architecture

Personal, native (Rust + GPUI) replacement for the MetaTFT app: same pages, no lag. Built on the
`smart-studio` GPUI base (Lens tokens, UI primitives, window chrome copied into `crates/tft-app`).
Personal use only — reads MetaTFT's unofficial JSON endpoints.

## Layout

```
crates/tft-core   data + logic, no UI (unit/integration tests in tests/)
crates/tft-app    GPUI desktop app (binary: TftCoaching)
overwolf-bridge/  tiny Overwolf app: forwards the player's own board (GEP) to the desktop app
```

## Data flow

```
MetaTFT JSON ──metatft_client (parallel fetch, StatsFilter)──► RawSources
   └─ meta_snapshot_builder ─► MetaSnapshot ─► meta_cache_store (%APPDATA%\TftCoaching\meta-cache.json)
                                    │                └─ refetch: >3h old, filter changed, format_version bump, "Làm mới"
                                    ├─ icon_cache ─► %APPDATA%\TftCoaching\icons\{champions,items,traits,augments}\*.png
                                    └─ AppRoot ─► AppScreens (9 pages) + pinned comp window + in-game launcher
TFT ─GEP─► overwolf-bridge ─POST 127.0.0.1:47811/gep─► gep_bridge_server ─► LiveScreen
   └─ GepStateAccumulator (own board/bench/items only) ─► comp_suggester ─► live page (hidden page, no overlay)
```

## Caching (never spam MetaTFT)

- `http_json_cache.rs`: every MetaTFT JSON request goes through a per-URL disk cache
  (`%APPDATA%\TftCoaching\http\`). TTLs (in `metatft_client.rs`): patch 30 min, comps / comp
  stats / unit-item-trait stats 3 h (per rank/day filter), best items 6 h, augment tiers 12 h,
  set lookup 24 h then ETag revalidation (304), player profile 10 min, comp details 3 h.
- "Làm mới" forces a refetch but never re-downloads anything fetched < 2 min ago.
- Errors / outages fall back to the stale cached copy; 4xx (e.g. unknown player) is reported.
- Filter clicks are debounced (300 ms); switching back to a recently used filter is offline.
- Icons: downloaded once (CDN cache 1 year); 404s remembered 7 days (`icons/missing.json`).
- `network_requests()` counts real requests; `tests/http_json_cache_requests.rs` proves the rules.

## New seasons (no hardcoded set)

Everything set-specific comes from the data: the set name (`comps_data.tft_set`) builds the lookup
URL, names/costs/traits/recipes/icons come from the lookup, cost filters are derived from the
units present. `season_cache.rs` remembers the current set; when MetaTFT switches to a new set the
old season's icons and cached responses are deleted automatically (old seasons are not kept).
Cache entries unused for 14 days are pruned. `SNAPSHOT_FORMAT_VERSION` invalidates the snapshot
cache when its shape changes. Only the Overwolf TFT game id (28164) is a constant.

## MetaTFT endpoints used

| Endpoint | Use |
|---|---|
| `api-hc.metatft.com/tft-comps-api/comps_data?queue=1100` | comps, carry builds, levelling |
| `…/tft-comps-api/comps_stats?<filter>` | comp placements |
| `…/tft-comps-api/unit_items_processed` | best items per champion |
| `…/tft-stat-api/{units,items_matches,traits}?<filter>` | champion / item / trait placements |
| `…/tft-stat-api/augments_tiers` | curated augment tier list |
| `…/tft-stat-api/patch` | patch label |
| `…/tft-comps-api/comp_details?comp=<id>&cluster_id=<id minus last 3 chars>` | comp detail tabs (positioning, options, early boards, unit/trait/rank stats, counters), lazy + cached 3 h |
| `data.metatft.com/lookups/<Set>_latest_vi_vn.json` (fallback en_us) | names, recipes, breakpoints, icons |
| `…/tft-stat-api/unit_detail_overall?<filter>&unit=<id>` and `…/unit_detail_items?<filter>&unit=<id>[&tier=1,2][&num_items=3][&artifact_count=0]` | the endpoints MetaTFT's own unit page calls (found in its `Units-*.js` chunk): star × item-count placements, per-day/patch placements (change vs previous patch), hex-cell counts, single items + 3-item builds. Champion detail view, lazy, 1 h TTL |
| `…/tft-stat-api/item_detail?<filter>&itemName=<id>` and `…/item_stage_detail?<filter>&item=<id>` | the endpoints MetaTFT's own item page calls: item placements per day/patch, placements per holder with and without the item, rounds held / won per stage and per holder. Item detail view, lazy, sequential, 1 h TTL |
| `…/tft-stat-api/trait_detail?<filter>&trait=<id>[_<breakpoint index>]` | the endpoint MetaTFT's own trait page calls (singular; `trait_details` is a 404): places of the boards with the trait (or one breakpoint) and per fielded unit. No per-day rows, so no trend. Trait detail view, lazy, 1 h TTL; its items come from the explorer's `items_unique` with `&trait=` |
| `api.metatft.com/public/profile/lookup_by_riotid/<REGION>/<name>/<tag>` | player page |
| `…/tft-explorer-api/{total,units_unique,items_unique,unit_items_unique,traits,recent_matches}?<filter>&compact=true&formatnoarray=true&<conditions>` | Khám phá page: placement counts of any unit/item/trait/level combination + breakdowns + 100 sample boards; 1 h TTL per URL (see below) |
| `api.metatft.com/tft-leaderboard/v2/<region>?offset=0&limit=1000` | region ladder (top 1000: rating text, games, wins, place sum; no top-4), cached 15 min; `<region>` = `pro` = known pro players of every server (~100, + `pro_name`) |
| `api.metatft.com/public/promotion_thresholds/latest` | LP cut-offs and player counts of Challenger / Grandmaster, all servers in one answer, cached 15 min |
| `matches*.metatft.com/<MATCH_ID>.json` (profile `match_data_url`) | one match's lobby (on click) |
| `cdn.metatft.com/…/file/metatft/{champions,items,traits,augments}/<stem>.png` | icons (64px) |

`<filter>` = `queue=<1100|1160>&patch=current|patch=19.1&b_patch=b&days=<1-7>&rank=<list>` (`meta_stats_filter.rs`,
matches MetaTFT's `Comps-*` code): a picked patch goes out as `patch=<version>&b_patch=<letter>` (`PatchChoice::query_part`;
`patch=19.1b` is silently IGNORED by the API = current data, the old bug that made the patch picker do nothing).
`rank` = any subset of `RANKUNKNOWN, IRON … CHALLENGER` (`meta_stats_rank_set.rs`: `Rank`, bitset `RankSet`, API names sorted
alphabetically like MetaTFT; serialized as a list, the old single floor value "Platinum"/"All"… still deserializes).
Double Up sends no `rank` (MetaTFT does the same). `Queue`/`PatchChoice` are `serde(default)`; `StatsFilter` is `Clone`.
Counts + patch names come from `tft-stat-api/games?days=7` (`metatft_games_summary.rs`; rows per day/server/rank/queue/patch
kept as `GameRow`s; `count(GamesQuery)` gives the number next to every menu choice: patches over 7 days, days for the
chosen patch, ranks for patch + days — within live drift of MetaTFT's menus; b-patches = rows with a non-empty b-version,
noise < 100k games dropped). Previous-set patches (MetaTFT lists e.g. 18.7 with `tft_set=TFTSet18`) are not offered.
Icon stems: champion/item = lowercased id, trait/augment = lowercased lookup `icon` field.

## Khám phá / Explorer (`metatft_explorer_{query,result,client,splits}.rs`, `explorer_bookmarks_store.rs`, `screens/explorer_screen.rs` + `screens/explorer/*`)
Found in MetaTFT's `Explorer-*.js` bundle (`https://www.metatft.com/assets/main-*.js` lazy chunk). All `GET`, no auth, work with
our normal User-Agent; every response is `{"data":[{"<key>":id|null,"placement_count":[n1..n8]}…],"filter_adjustment":{"override_applied"},"resolved_patch"}`
(`compact=true&formatnoarray=true`). Games/avg place/top 4/win are all derived from `placement_count`.
- Base filter = the global `StatsFilter::query()` (`queue=1100&patch=current&days=&rank=&permit_filter_adjustment=true`), so the page follows the rank/days bar; a new snapshot filter refetches.
- Conditions are AND-ed; repeated params are AND, a comma list inside one param is OR:
  unit `unit_unique=<unit>-1`; unit min star `unit_tier_numitems_unique=<unit>-1_<s>_.*,<unit>-1_<s+1>_.*,…`;
  item `item_unique=<item>-<n>`; item on unit `unit_item_unique=<unit>-1%26<item>-<n>` (n = min copies; repeating the param is NOT 2 copies — `ItemCond::count`, chip shows ×n); trait `trait=<trait>_<t>,…` (t = 1-based breakpoint index);
  level `level=<n>`. (`<x>-N` is "at least N copies".)
  Unit item count (`UnitCond::items`): third part of `unit_tier_numitems_unique` = exactly 0-3 items (`<unit>-1_.*_0`; "2+" = `_2,…_3`), combined with the star level as every (star, count) pair; `exact_star` sends one tier.
  Exclusion (`excluded` on `UnitCond` / `ItemCond` / `TraitCond`): ONE `!` in front of the value (`unit_unique=!<unit>-1`, `trait=!<t>_1,<t>_2`) negates the whole comma list
  (checked live 2026-12-13: with + without = all games, and item counts 0-3 sum to the unit's games; a `!` before each list entry does NOT mean that). `!unit_item` = boards without that item on that unit, boards without the unit included.
  The items / builds tables follow `ExplorerQuery::main_unit()` = first unit that is not excluded; excluding a unit drops the items pinned on it.
- Endpoints: `total` (headline), `units_unique` / `items_unique` / `traits` (rows `<id>-1` / `<id>-1` / `<id>_<tier>`: stats of query + that extra condition),
  `unit_items_unique` (rows `<unit>-1&<item>-1`, used instead of `items_unique` when the query has a unit: items held by the first unit),
  `recent_matches` (100 recent boards: placement, level, traits, `unit_tier_numitems` = `<unit>_<star>_<nItems>`, `unit_buildNames`; also carries player Riot IDs, which we drop at parse time).
  `unit_builds/<unit>` (rows `<unit>&<item>|<item>|<item>`: item sets of the first unit; HTTP 500 unless that unit is a condition),
  `exact_units_traits2?…&num_unit_slots=<6-11>` (rows `<unit>&…|<trait>_<tier>&…`: exact boards of N units, works with an empty query;
  parsed in `metatft_explorer_builds_comps.rs`, min 20 games, most played first, 100 comps / 150 builds max).
  Splits (`metatft_explorer_splits.rs`, ONE fetched at a time = `ExplorerOptions::split`): `extra_traits` (rows `<trait>-<n>` = n units above the
  active breakpoint, null = none), `server` (rows `VN2`…) and `rank` (rows `GOLD`…/null; uses `StatsFilter::query_all_ranks()`). Server / rank
  also GET the same endpoint without conditions (shared, cached): `popularity` = query share there ÷ overall share (×1 = as common as
  everywhere; MetaTFT's own "Play Rate" uses another, unpublished normalisation). Ranks Iron → Challenger, unknown last.
  Server popularity is dropped when MetaTFT widened the rank filter (baseline is not widened). Rank rows are coloured against
  their own games-weighted average (`rows_avg_place`), not the rank-filtered headline; the AI result flags `all_ranks`.
  `level` (rows `"4"`…`"11"` = player level at the end, low to high, share %, no baseline) is requested without the query's own level condition,
  so its rows are also compared with their own total. `unit_tiers_unique` returns HTTP 500.
- Client = 7-9 parallel requests (total, units, items, traits, recent, exact comps, the split [+ its baseline], [+ `unit_builds` with a unit]) through
  `get_cached_json` (1 h TTL, ETag); `total` failing = error, a failing table is listed in `ExplorerResult::missing`.
  `fetch_explorer(query, filter, ExplorerOptions { comp_size, split }, force)`; changing board size / split refetches, the rest comes from the disk cache.
  The page gets every row from 20 games up (it has its own min-games box, default 50); the AI tool and trait detail keep their own floors (0.5% `noise_floor`; 0.1% for builds, boards and +1 traits). Rows already in the query are removed.
  `filter_adjustment.sample_size` of `total` = games before the conditions (`sample_games`, the % next to the game count).
- "Đội hình hay gặp" = sample boards grouped into snapshot comps by unit overlap (>= 60% of the comp's units, min 4); it is a sample of 100 boards, not a full distribution.
- UI = MetaTFT's Data Explorer: ONE scrolling page with the filter card, the results row (conditions, overall numbers, placement bars) and tabs
  (`ExplorerTab`: Tướng, Trang bị, Bộ trang bị, Tộc hệ, Đội hình, +1 Tộc hệ, Trận gần đây, Server, Rank, Cấp), each one full-width table drawn by the same
  `explorer_table_rows.rs` (filter + sort) / `explorer_table_view.rs`. Most played first; 60 rows (20 comps / boards), then "Hiện thêm". Opening a split tab sets `ExplorerOptions::split` and fetches it.
  Never put a scroll area inside this page: GPUI gives a wheel event to every nested scroll area under the cursor, and `overflow_y_scrollbar()` areas created by one call site share
  a scroll position unless given an `.id` on the returned `Scrollable`. Popups that must scroll (filter search, saved filters) use `.occlude()`.
- "± Hạng" = MetaTFT's Place Change: average WITH the row minus average of the query's boards WITHOUT it (`ExplorerStats::change_vs_rest`, from placement counts; "—" when every board has it).
  Level / rank rows compare with the sum of their own rows. "So với thường" (units) = average here minus the unit's overall average (`unit_stats`), MetaTFT's Unit Delta.
- Saved filters (`explorer_bookmarks_store.rs`, `explorer/explorer_bookmarks_panel.rs`): button "Bộ lọc đã lưu" = named bookmarks (max 50, same name overwrites, blank name = the conditions as text) and the last 10
  filter sets that loaded (a set that only extends the newest one replaces it), in `%APPDATA%\TftCoaching\explorer-bookmarks.json`. Written with `write_file_atomic`; bad entries are dropped one by one, a non-JSON file is kept as `.json.bad`.
- Filters: one search box over units, traits, items and levels (`explorer_filter_search.rs`; up to 6 matches also list variants: 3 items, 2★+, 3★, excluded, each breakpoint), then a card per condition (`explorer_filter_cards.rs`: Có / Không có, stars and breakpoints = from here up, click again = exactly; item count, copies, holder) and 3 suggested units. Table rows are clickable too. 350 ms debounce, work on the background executor, stale responses dropped by `request_id`.
- Dev: `TFT_EXPLORER_TAB=units|items|builds|traits|comps|extra-traits|games|server|rank|level`; `TFT_EXPLORER_QUERY=unit:DA_Jhin19:2,item:DA_InfinityEdge@DA_Jhin19,trait:DA_Virtuosos19:2,level:9` (`unit:<id>:<minStar>:<minItems>`, leading `!` = excluded; preset queries are not recorded as recent), `TFT_EXPLORER_PICKER=search|bookmarks` (off-screen captures).
- Limits: level cannot be excluded; no augment conditions or stats (project rule); level is one exact value (5-10); items cannot be pinned to a star level; the explorer is current-patch only (`patch=current`).

## Bảng xếp hạng (`metatft_leaderboard_client.rs`, `screens/leaderboard_screen.rs` + `screens/leaderboard/*`)
- Core: `fetch_ladder(region, force)` → `Vec<LadderEntry>` (rank, riot_id, rating text, games, wins, place_sum; `avg_place()` / `win_pct()`); one request per region (limit 1000 = API max, Challenger → Diamond), `http_json_cache` TTL 15 min. `puuid` and per-filter stats of the response are ignored.
- UI: region chips (same 13 servers as "Lịch sử đấu", VN2 default), accent-insensitive name search (`text_search`), virtualized `uniform_list`; rank emblems from `rank_emblem_cache` (small, background download per tier, coloured initial until then). Loads lazily on first render and on region switch.
- Cut-offs (`fetch_cutoffs`, `leaderboard_cutoffs_bar.rs`): "Điểm cần để lên bậc" above the table; loads beside the ladder, a failure only hides it.
- "Tuyển thủ" chip = `fetch_ladder(PRO_LADDER)`: same table with stage name and server; no cut-offs. Nothing is stored beyond the HTTP cache.
- Row click: `NavTarget::Player { region, riot_id }` opens "Lịch sử đấu" on the player's own server (pros on a server that page lacks are not clickable).

## Table sorting (`ui/ui_table_sort.rs`)
- Small tables (unit / item / trait detail, Explorer, leaderboard, player stats + insight, comp units) share it: the view owns one `TableSorts`, implements `SortableTables`, draws headers with `sort_head` / `sort_captions` and rows from `sorted(table, rows, value)`.
- A header cycles best first, reversed, default order (usually a score no column shows). Missing values stay last; ties keep the default order.
- Tables with "Xem thêm" sort every row; top-N lists ("hay dùng", stage holders) sort only the rows they show. The summary cards "tốt nhất" / "đề xuất" above a full table are fixed recommendations.
- The Tướng, Trang bị and Tộc/Hệ pages keep their own `SortKey` lists.

## Pages (`crates/tft-app/src/screens`)

Đội hình (comps), Tướng (units), Trang bị (items), Lõi (MetaTFT-style augment tier list, out-of-game only — see "Lõi" below),
Tộc/Hệ (traits), Ghép đồ (recipe grid), Xếp đội hình (MetaTFT-style team builder, see below),
Lịch sử đấu (profile + match history, MetaTFT player-page layout, last search remembered), Đồ khởi đầu (held components →
best comps, Ctrl+9), Biến động (meta shift, Ctrl+0, see below),
Trong trận (live board + top 3, hidden).
Khám phá groups three pages as tabs (`explore_group.rs`): Thống kê tổ hợp (`Page::Explorer`), Biến động meta (`Page::MetaShift`), Công cụ (`Page::Tools`). They stay separate `Page`s (remembered page, links, Ctrl+K, Alt+← unchanged); the sidebar shows only Khám phá (`Page::SIDEBAR` has 12 entries, `sidebar_entry()` maps the tabs to it), so Ctrl+0 is now Khám phá.
Contract: `new(window, cx)`, `set_snapshot(Rc<MetaSnapshot>, cx)`, `Render`; filtered/sorted lists
are cached in each screen and rebuilt only when inputs change.

Layout standard (`ui/ui_layout.rs`), used by every page:
- **Page header:** one title row per page (`page_header`: title 20/bold, muted one-line subtitle, trailing controls). The root draws it from `Page::label()` + `Page::root_subtitle()` and puts the data filter chip at its right. Pages returning `None` there (comps, explorer, leaderboard, Smeech) draw their own header; explorer and leaderboard use the same `page_header` helper.
- **Cards:** bordered `surface` with radius LG and 14px padding (`ui_card`). No `surface_raised` fills on pages; that token is for floating layers only.
- **Buttons:** compact (Sm 24px / Md 28px, 12/13 medium labels). Primary = neutral fill + line, for the one main action of a view (no accent-filled buttons; the accent only marks what is selected); Secondary = outlined; Ghost = no fill or line.
- **Toggles:** single-choice groups and on/off filters use `ButtonVariant::Selected` for the active option (accent text and line, like the comps filter chips) and `Secondary` for the rest, via `toggle_button`; on/off filters add a check icon.
- **Scrollbar gutter:** every scrolling area keeps `SCROLL_GUTTER` (12px) free on the right (`.pr` on the scroller, `.mr` on a table header outside it) so the thumb never covers the last column.
- **Section headings:** card and block titles use `section_title` (14/semibold, optional muted caption note); the player page's `panel` / `section_heading` follow the same size. Small labels inside a card use `comp_view_parts::section_label` (12/semibold/muted).
- **Tables:** header cells are caption/semibold/muted over a 1px bottom line, with a "Bậc" column for the tier badge (24x22). Single-line rows are `TABLE_ROW_H` (40px) tall (items, traits, leaderboard); two-line rows (units) are taller.
- **Glyphs:** standalone arrows, close marks and expand carets are icons (`button_icon`), never text characters. Dropdown chips append a chevron icon, removable chips a close icon, selected menu rows a check icon. Sort direction (`sort_arrow`) and trends use chevrons too. Star levels (★) stay text.
- **Marks:** tier letters, placements and rank initials are `ui_mark` / `ui_grade_mark` (`ui/ui_badges.rs`): coloured text on `fill-secondary`, never a solid coloured block. Pills follow the same rule.
- **Rows with a coloured left bar** (comps list, match history, Explorer games): square corners, no left border, the bar is the edge. Never round them.
- **Icon meaning:** chat = AI assistant ("Hỏi AI", chat panel, AI settings), bookmark = saved filters / teams, import = paste a code. A page uses the same picture in the sidebar and in quick search.
- **Modals** (`ui/ui_modal.rs`): one frame for all of them (`modal_layer` scrim, `modal_panel`, `modal_header`, `modal_close_button`). Large (max 1160px, 92% tall): comp / entity detail, open match, team builder. Medium (max 780px): augment, settings. `AppRoot` mounts them, and quick search, inside its main content area (the page column), so neither they nor their scrim cover the sidebar or the AI chat beside it. The sidebar stays usable: choosing a page, even the current one, closes every modal. Pages with their own modal (match, augment) hand it over through `AppScreens::render_page_modal`; it keeps the keyboard except while the chat (`AppRoot::chat_focus`) or a layer above is in use. Esc / Alt+← close the topmost one.
Button standard (`ui/ui_button.rs`):
- **Action buttons:** start with a small `button_icon` (13px in Sm, 15px in Md) followed by the label. Arrows are drawn as icons, never as text such as "→" or "✓".
  - refresh = retry / reload
  - trash = clear
  - chevron-down = show more
  - external-link / arrow-right = open elsewhere
  - pushpin = pin
- **Header and toolbar actions:** icon-only ghost buttons with a tooltip.
- **Segmented toggles** (tabs, regions, windows): text only. Selected = active, Secondary = not.

Lõi page under 820px wide (`page_width`, measured by a canvas): tier labels shrink to 44px, the toolbar wraps, and the selected augment's detail moves above the rows (full width, max 280px tall) instead of a 300px side panel. Comps list rows wrap when the page is narrow, for example with the AI panel open. The board keeps a minimum width (`BOARD_MIN_W` = 280px), and the stats and actions move to a second line instead of the units stacking into one column.

The old live-board overlay (`overlay_window.rs`, a `WindowKind::PopUp` mirroring the live page) is
removed from the app: the module is parked (`#[allow(dead_code)]`, no caller, no header button, no
hotkey). Over a match the app uses the in-game pieces instead: the pinned comp window (default
Alt+W) and the in-game launcher / app-over-the-game toggle (default Alt+Q), both described below.
Global hotkeys are Win32 `RegisterHotKey` (`global_hotkey.rs`), rebindable in Cài đặt > Phím tắt
(see "Global hotkeys" under Settings); all of it works over TFT in borderless/windowed mode, not
exclusive fullscreen.

## Research extensions (plan `plans/261210-1755-meta-research-extensions/`)

- **Đồ khởi đầu** (`tft_core::starting_components_finder`, `screens/starting_components*`): click
  held components (≤ 6, duplicates ok) → comps ranked by 0.55 × fit (held components used by the
  carries' recipes, + bonus per distinct carry item the held pairs craft, ≤ held/2) + 0.45 × strength
  (avg place normalised over non-situational comps); situational −0.08; zero-fit comps hidden.
- **Biến động** (`tft_core::{meta_shift_diff, previous_patch_snapshot_store}`, `screens/meta_shift*`):
  in-patch trend from `MetaComp.trend`, and diff vs the previous patch. MetaTFT ignores
  `patch=<older>` (checked 2026-12-10), so the refresh path calls `remember_previous_patch(new)`
  before `save_cached`: a newer patch of the same set rotates the cached snapshot into
  `meta-previous-patch.json`; a new set deletes it (also from `season_cache::on_set_seen`). Comps
  match by id only if units overlap (Jaccard ≥ 0.5), else by units (≥ 0.55, same main carry);
  movers must beat 2 × standard error from game counts. Loaded/diffed off the UI thread.
- **Pinned comp window (in-game)** (`pinned_comps_window.rs`, `pinned_comps/*`, `pinned_comps_state.rs`,
  `app_root_pinned.rs`): like MetaTFT's pinned comp overlay. One comp (`MAX_PINNED = 1`, pinning
  another replaces it; global `PinnedComps`, saved in prefs, dropped when it leaves the meta).
  Its global hotkey (default Alt+W) opens a `PopUp` window at the remembered position; `WS_EX_NOACTIVATE` +
  `WM_MOUSEACTIVATE → MA_NOACTIVATE` keep clicks from stealing focus from the game. Collapsed
  (default) it is one strip (`pinned_comp_strip`): ⋮ drag grip, the final board cheapest first
  (36 px portraits, ★★★ targets, carry items, names, hover cards; `comp_unit_cell`, shared with the comps rows and the detail boards), open / hide icons and
  ˅. Expanded it adds `CompDetailView::new_compact` (`screens/comps/compact_detail_tabs.rs`): tabs
  Lên cấp (early + per-level boards, reusing `render_board_column`), Trang bị (`render_units_tab`),
  Tộc/Hệ (`traits_section`), Số liệu (KPI tiles + `stats_sections`); details fetched by
  `pinned_comp_detail_loader`. As wide as the strip of the pinned board (min 456 px, same collapsed or
  expanded), height fitted to the content
  (`pinned_window_fit_height`: measured in `on_children_prepainted`, resized with
  `SWP_NOACTIVATE`, capped at 560 px then scrolls). Dev: `TFT_CAPTURE=1
  TFT_OPEN_PINNED=1|expanded` (+ `TFT_COMPACT_TAB=0..3`) opens it off-screen for screenshots.
  Hover cards are drawn outside the window (`pinned_window_hover_card`: a second click-through popup, parked off-screen between cards); no edge resizes it.
  **Cỡ overlay** (Cài đặt > Giao diện, 85-130 %, `UiPrefs::overlay_scale`): `pinned_window_zoom` zooms the whole
  window by multiplying the DPI of its `WM_DPICHANGED` (GPUI has no window zoom).
- **In-game mode** (`in_game_mode.rs`, `in_game/*`): like MetaTFT. Every 2 s `game_window_probe`
  looks for the match window (class `RiotWindowClass`, exists only during a match). When one
  starts on the monitor the app is on, the main window is minimized (placement saved), a 58×44
  topmost no-activate launcher (⋮ grip + logo) opens 200 px left of the game's top-right corner
  (position kept for the next match) and the pinned comp window opens if a comp is pinned. The
  logo or the app hotkey (default Alt+Q) shows the app centered over the game at 1300×700 (≤ 90 % of it, topmost) or
  minimizes it again. When the match ends the launcher closes and the saved placement comes back
  (still minimized, user's "always on top" restored). App on another monitor: nothing changes.
  Native moves are posted (`spawn_in`) so they never run inside a GPUI update. Dev:
  `TFT_CAPTURE=1 TFT_OPEN_LAUNCHER=1` opens the launcher off-screen.
- **Dragging the small windows** (`window_drag_mover.rs`): the pinned strip and the launcher drag
  from anywhere (⋮ only marks it). `WS_EX_NOACTIVATE` windows do not drag reliably through the OS
  caption (`HTCAPTION`), so a left mouse-down starts a loop that follows `GetCursorPos` and moves
  the window with `SWP_NOACTIVATE` until the button is up (3 px threshold; the click ending a drag
  is ignored via `DragFlag`). Positions are saved on release: `pinned_window_origin`,
  `launcher_origin`; the app over the game saves its rect when hidden (`in_game_app_rect`).

## Settings ("Cài đặt", `settings_view/`, `app_root_settings.rs`)

- **Entry points:** the gear in the top bar, the AI panel's gear and its "Mở cài đặt" notice (`OpenAiSettings` event). A modal (shared frame, Medium): a nav column on the left, the active section on the right. Esc closes it first (before the playbook modal).
- **Giao diện:** theme (same as the header sun/moon button) and font size.
  - Font size: `design_tokens::text_size::SCALES` = Nhỏ 0.9 / Vừa 1.0 / Lớn 1.1 / Rất lớn 1.2.
  - `text_size::{micro,caption,body,headline,title}()` are functions scaled by `set_font_scale`. Use `text_size::scaled(px)` for hand-sized labels.
  - The scale is kept in `UiPrefs::font_scale` and applied at start-up. Root line height is relative (1.38) so lines grow with the text.
- **Tài khoản của anh:** own Riot ID + server, stored as `LlmSettings::owner_riot_id` / `owner_region` in `llm-settings.json`.
  - `tft_core::owner_player` resolves the owner: the saved server, else the region of an earlier lookup / follow of that Riot ID, else VN2.
  - Used by "Lịch sử của anh" (`player_history_cache`, never the last searched player) and by the AI chat's player context.
- **Trợ lý AI:** Base URL, model, API key (moved out of the chat panel). Saving emits `Saved`; the chat reloads its settings (`ChatSidebar::apply_settings`) and the owner history reloads.
- **Phím tắt:** the two global hotkeys (editable, `settings_view/hotkey_section.rs`), then a read-only list of the fixed shortcuts; keep that list in step with `app_shortcuts.rs`.
  - **Global hotkeys:** show / hide the app (default Alt+Q) and show / hide the pinned comp window (default Alt+W). A binding is Ctrl / Alt / Shift / Win (at least one) + a letter, digit or F1–F12, or "off" (`hotkey_binding.rs`: text form "Ctrl+Shift+F5", validation, Win32 codes; unit-tested). Kept in `UiPrefs::hotkeys` ("" = off; missing or unreadable text = default).
  - "Đổi" records the next combination: a `cx.intercept_keystrokes` subscription swallows every key (so Esc cancels instead of closing the window and Ctrl+K does not open quick search) and `global_hotkey::set_suspended(true)` unregisters the current hotkeys meanwhile. The other action's combination is refused. "Tắt" turns one off, "Mặc định" restores the default.
  - `global_hotkey.rs`: the wanted bindings live in a static (`set_bindings`); a change posts `WM_APP` to the hotkey thread, which unregisters the old ids and registers the new ones (no restart) and reports per action whether Windows refused it. The settings row then shows "Phím tắt này đang bị chương trình khác dùng".
  - Tooltips read the current binding: `global_hotkey::label(action)` (launcher) and `pinned_comps_window::HOTKEY_LABEL` (a `Display` value, so `{HOTKEY_LABEL}` in the pin / hide tooltips prints it).
- **Dữ liệu:** cache folder path + "Mở thư mục"; Start menu shortcut on / off (`start_menu_shortcut.rs`:
  created on the first start and when the exe path changes, so a deleted one stays deleted; never
  by debug builds or `TFT_CACHE_DIR` runs).
- **Dev aid:** `TFT_OPEN_SETTINGS=appearance|account|ai|shortcuts|data`.
## Comp detail ("Triển khai" modal, the only container)

- **One comp detail, one container.** `screens/comps/comp_detail_view.rs` (`CompDetailView`) is the
  only comp detail: tabs Triển khai | Tướng & Trang Bị | Tộc/Hệ & Số Liệu | Lõi & Ghi chú pro | Khắc Chế
  (`detail_tabs.rs`, bodies in `tab_*.rs`), shown only by the "Triển khai" modal
  (`comp_playbook_modal/mod.rs::sync_comp_view`). The old comps page side drawer was removed (it duplicated it).
- **"Triển khai" tab** = boards by stage / final level with round win rates, hex positioning, levelling
  steps, shopping priority (`tab_options*.rs`), then "Ghi chú & mẹo từ pro" (`tab_pro_notes.rs::render_pro_tips_card`:
  unlocks + note lines of every guide; absent when no guide has any), then `tab_plan_extras.rs`: first item per
  carry, champions to unlock, 3★ targets and "Lịch sử của anh" (plan from `tft_core::comp_playbook`).
  Every block is a `ui_card`, `tab_options::BLOCK_GAP` apart; cards of one line end at the same height.
- **Loading stays with the owner.** The modal loads `comp_details` lazily (in-memory cache; the comps page
  prefetch warms the disk cache) and pushes them in with `set_details` (no-op when unchanged). The view keeps
  tab / board-tab state and emits `Retry(id)` ("Thử lại") and `OpenComp(id)` (counter clicked: the modal
  opens it with "← Quay lại").
- **Player history is app-wide** (`player_history_cache.rs`, a gpui Global): last searched player's
  matches, `fetch_profile` (10 min disk cache) + 5 min reuse in memory, dropped on a season change.
- **Modal** (`comp_playbook_modal/`): `NavTarget::Comp(id)` from anywhere (hover cards, palette, chat,
  pinned window, a comps page row click / Enter) opens it over the page. Fixed header
  (levelling, difficulty, "Tình huống", lock badge, stats, Hỏi AI, Ghim, Xem trên trang Đội hình, ✕), body = the shared view. It also hosts champion / item /
  trait / augment cards (`entity_modal_view.rs`) with "← Quay lại". Scrim below the app header; panel
  min(1120, 94%) x 92%.
- **Keys:** Alt+1..5 switch the detail tab of the open modal (on the comps page they first open the
  selected row's). Esc closes quick
  search, then the modal. Alt+Left / mouse Back close it.
- **Dev aids:** `TFT_OPEN_COMP=<comp id|first>` opens the modal;
  `TFT_COMP_TAB=0..4` picks the first tab.

## Unit unlocks (set mechanic)

- Lookup `units[].unlock` → `UnitInfo::unlock: Option<UnitUnlock { level_required, conditions }>`
  (resolved localized `conditions[].text`, markup stripped; `manual_conditions` fallback).
  `SNAPSHOT_FORMAT_VERSION` 6.
- UI: gold lock badge on champion icons ≥ 24px (`game_icons::lock_badge`), "Cần mở khóa · từ cấp N"
  box in the champion hover card + unit detail (`entity_hover_card::unlock_block`), and a
  "Tướng cần mở khóa" section in the comp overview.

## Champion detail view (`unit_detail_view/`, `unit_detail_{raw,stats,client}.rs`)

One entity (`UnitDetailView`) shaped like MetaTFT's `/units/<id>`, shown in the champion modal
(`entity_modal_view.rs`; clicking a row of the "Tướng" page opens it — rows never expand inline;
one entity per champion kept in `CompPlaybookModal::unit_views`; item/trait/augment modals are
unchanged). Left: portrait/role/traits, "Kỹ năng | Chỉ số" tabs, unlock, "Chỉ số" (avg place + pick
rate with change vs previous patch), "Vị trí" hex heat map, "Phân bố sao", "Phân bố số đồ". Right:
"Bộ đồ đề xuất" + "Đồ tốt nhất" (top 5) and a tab panel Bộ đồ | Trang bị | Vị trí | Đội hình |
Xu hướng (star chips, "Đồ cổ vật" toggle, "Mở trong Khám phá →", 25 rows + "Xem thêm").
- Snapshot-only parts (name, traits, ability, stats, unlock, comps) render at once; the numbers
  come from `fetch_unit_detail` (2 parallel GETs through `http_json_cache`, 1 h) on a background
  thread; a generation counter drops stale answers; chip toggles refetch only the items URL's data.
- `compute_unit_detail` (pure, tested on trimmed real fixtures) ports MetaTFT's own scoring:
  place change = avg + 1.282·se − avg of the unit's other games; tier S/A/B/C/D from a play-rate
  weighted score (rescaled when < 3 rows reach S); builds with items unknown to the lookup are
  dropped. Defaults match MetaTFT: any star, 3-item units, artifacts included.
- Change vs previous patch = newest patch's latest day vs previous patch's latest day (from
  `dates`); pick rate = 8 × the unit's boards / all games of that day.
- Dev aids: `TFT_UNITS_SELECT=<unit id>` highlights a champion on the Tướng page, `TFT_OPEN_ENTITY=champion:<id>` opens its modal,
  `TFT_UNIT_DETAIL_TAB=items|position|comps|trends`.

## Item detail view (`item_detail_view/`, `item_detail_{raw,stats,client}.rs`)

`ItemDetailView` (entity) shaped like MetaTFT's `/items/<id>`, shown in the item modal; clicking a row of the
"Trang bị" page opens it (`CompPlaybookModal::item_views`, kept like `unit_views`). Cards:
header (icon, recipe links, stat line, description, "Hạng TB (hôm nay)" + "Tỉ lệ chọn" with change
vs previous patch, window Hạng TB / Top 4 / Nhất / Số trận, "Đội hình dùng trang bị này"), "Tướng
cầm tốt nhất" (top 6), "Theo giai đoạn" (click picks the stage), "Cầm ở giai đoạn N" (top 6) and the
full holder table (15 rows + "Xem thêm"). The list gains a "Hay cầm" column (3 champions that list
the item among their most built ones).
- `fetch_item_detail`: 2 sequential GETs through `http_json_cache` (1 h); generation counter drops
  stale answers; a filter/patch change refetches.
- `compute_item_detail` (pure, tested on a trimmed real answer, numbers match MetaTFT's page):
  holder place change = avg with the item − avg of that unit's other games; holder play rate =
  games with item / unit's games; ranking = −change × (games / biggest holder)^0.15; holders under
  max(30, 0.2 % of the item's boards) are dropped. Stage round win = rounds won / rounds held,
  coloured against every board of that stage; stage play rate = rounds held / all rounds. Headline
  pick rate = boards with the item / games of the latest day; change vs previous patch shares
  `unit_detail_stats::trend_and_delta_of` (per_game = 1, units use 8).
- List columns follow the measured list width (canvas, like the comps page), not the window:
  "Hay cầm" from 760 px, play rate + games from 910 px (the AI panel can halve the page).
- Dev aid: `TFT_ITEMS_SELECT=<item id>` highlights an item on the Trang bị page; `TFT_OPEN_ENTITY=item:<id>` opens its modal.

## Trait detail view (`trait_detail_view/`, `trait_detail_{raw,stats,client}.rs`)

`TraitDetailView` (entity) in the trait modal; a row click or Enter on the "Tộc / Hệ" page opens it
(↑↓ in the search box still only move the side panel). Cards: the hover card's text, "Theo mốc" (snapshot stats per
breakpoint + "Mọi mốc"; a row picks the breakpoint), "Tướng tốt nhất" and "Trang bị tốt nhất" (10 rows + "Xem thêm");
the modal adds "Đội hình dùng …" below.
- `fetch_trait_detail`: 2 sequential GETs (1 h); the items request may fail alone (the card says so).
- Change = avg place with the unit / item − avg of all the trait's boards; ranking = −change × (games / biggest)^0.15;
  rows under max(30, 0.5 % of the boards) and components are dropped. Unit counts include duplicate copies (share capped at 100 %).
- Dev aid: `TFT_OPEN_ENTITY=trait:<id>`.

## Entity detail modal

- `NavTarget::Unit/Item/Trait/Augment` (any link, palette, chat, hover hint) opens a detail card in the
  same modal as the comp playbook (`comp_playbook_modal/entity_modal_view.rs`): champions, items and traits show their
  detail view (above); augments the hover card's content full size. Traits and augments also list "Đội hình dùng …" (meta comps using it, best avg first; a row opens that comp's
  playbook). "← Quay lại" / Alt+← / mouse Back walk the modal's view stack before closing; Esc closes.
- Buttons: "Lọc đội hình theo mục này" (`NavTarget::CompsFiltered`) and "Xem trên trang …"
  (`NavTarget::OnPage(Box<target>)` = the old page navigation). List rows inside the pages still
  select in place.
- Dev aid: `TFT_OPEN_ENTITY=champion:DA_Jinx19` (item: / trait: / augment:).

## AI match analysis

- "Hỏi AI phân tích trận" puts a short editable question (match id + Riot ID + server) in the chat input. The chat model reads the
  default skill `phan-tich-tran` (`tft-core/src/default_agent_skills/phan-tich-tran.md`, seeded via
  `agent_skills_store`; new defaults are seeded once into existing installs, `.seeded` marker; a rewritten default replaces
  the old text only if unedited: add the old text's hash to `agent_skills_default_upgrade.rs`) and
  calls `get_match_detail` (`llm_chat_tool_match.rs`): lobby of 8 (placement, level, eliminated
  round/minute, gold left, kills, board strength rank, 3★ count, traits with breakpoints, units with
  stars/items/unlock, matched meta comp with tier/levelling/carry builds) + the app's analysis of
  the player (level/items vs lobby, missing units, contested, carries vs popular items, notes, LP).
  End-of-game data; `has_round_data` says whether `get_match_rounds` (`llm_chat_tool_match_rounds.rs`) can tell how it went:
  one line per round, level-ups, phases, streaks, rolls, the board at the end of each stage, or (with `rounds`, max 4) both boards
  with positions, bench, buys and damage. Same recording and limits as the round tabs. The skill explains the match and follows the question asked (owner decision): no fixed
  template, mistakes are listed only when asked for.

- Comp details are prefetched: on every snapshot `CompsScreen::prefetch_details` loads each listed /
  mainstream comp's `comp_details` in the background, one at a time with a 250 ms pause (disk cache
  3 h, gzip; ~290 KB raw JSON per comp, ~30 comps), into the in-memory map (augment filter, suggestions) and the
  disk cache, so the modal opens instantly. A newer snapshot cancels the run; a prefetch failure stays silent (opening retries).

## Lịch sử đấu — nav key `player` (`player_profile*`, `screens/player_screen.rs` + `screens/player/*`)

- `player_profile` normalizes MetaTFT's profile (raw serde structs in `player_profile_raw_models`):
  rank / peak / ladder position (`server_rank`), ranked placement counts of the whole set,
  final ranks of earlier sets (`rating_history`, "TFTSet9_2" = 9.5), LP history, matches.
- LP per match: `summary.player_rating_numeric` is the rating *before* the match (newest first),
  so `lp_delta` = next newer ranked match's before-rating (or the current rank) − this one's.
  The current rank only counts when `ranked.timestamp` is after the newest ranked match.
  Unknown ratings break the chain; jumps > 200 (missing games, decay) are dropped.
- `player_profile_insights` (pure): queue filter (Tất cả / Xếp hạng / Thường) + window (20 / 50 /
  cả mùa) → avg place, top 4 / win, placement spread, LP ±, avg level, most played champions,
  traits (2nd breakpoint+, or the last one for unique traits) and items (once per match) with avg place / top-4.
- UI (MetaTFT player-page layout, `player_page_layout`): search row (`player_region_picker` "VN ▾"
  popup, Riot ID box with ✕, "Tìm Kiếm" — an empty box looks up the owner from Cài đặt › Tài khoản,
  `owner_player`; none set → the dropdown explains how, linking `NavTarget::OpenAccountSettings`), then
  underline queue tabs (Tất cả chế độ / Xếp hạng / Thường, drive every number on the page), then
  the overview row of two columns stretched to one height. Left (260px) = `player_profile_card` (big rank emblem, Riot ID,
  rank line in ĐNG, region chip, ladder, "Tổng Kết" tiles, "Thẻ Người Chơi" pills, "Lịch Sử ĐNG"
  = current set highlighted + earlier sets, 3 shown then "Xem thêm", peak as tooltip; on a page wide
  enough for the chart beside the medal strip it is a tile strip under the top card instead, so the
  columns end together). The profile
  icon (`profile_icon_cache`, MetaTFT CDN `profileicons/profileicon<id>.png` → `icons/profile/<id>.png`)
  sits in the emblem's crest. Right = top card (`player_recent_matches_card`: 2-row
  medal strip + 1st..8th bars next to 3 stacked tiles, "Phong Cách Chơi" sliders | 
  `player_lp_trend_card`: LP `LineChart`, gridlines on 100-LP divisions, "dd/mm" axis, window
  toggles 20/50/100/cả mùa; wraps under when narrow). Below the row, full page width: underline tabs "Trận Gần Đây" /
  "Thống Kê" / "Insight" with the match search box or window toggles on the right. Match rows use
  the comps-row frame (`match_row_frame`: 4px placement-coloured bar, neutral border, accent when
  open): placement + queue, time, length · last round (lobby rank = tooltip); level badge over LP
  after + ±; board value (gold value of the board, bar in the placement colour); traits as
  tier-coloured chips (`player_trait_tier_badge`: bronze / silver / gold / chromatic / unique,
  sorted like MetaTFT) over units; the looked-up player's tactician portrait (`summary.little_legend` UUID →
  MetaTFT CDN `tacticians/<uuid>.png` → `icons/tactician/<uuid>.png` via `profile_icon_cache`) with
  the level badge under it. Augments never parsed.
- Match modal (`player_match_modal`, click a row; ✕ / Esc / outside click closes; shared Large
  frame): header = placement badge, "Hạng N · queue" + LP, one meta line, icon actions
  (copy summary / copy id / MetaTFT) + "Hỏi AI phân tích trận"; the final board on a subtle
  strip; underline tabs "Người chơi (8)" (default, like MetaTFT's "Players";
  `player_match_lobby_view`: avg opponent rank / patch / length line, then per player placement,
  level badge, name + rank emblem, elimination time · round · gold · kills, board value + lobby
  rank with a bar vs the strongest board, every active trait over the units; the looked-up player
  highlighted) / "Phân tích" (5 equal stat tiles, then "Nhận xét" card with icon markers next to
  "Đội hình meta" + "Trang bị tướng chủ lực" table). MetaTFT's Shop Analysis
  (roll luck) is not built.
- Round tabs of the match modal, shown only when `PlayerMatch::timeline_url` is set (the player had
  MetaTFT's desktop app on; the profile's `app_matches` is linked by elimination time, ±120 s):
  "Tổng kết" (tiles, standings chart, win rate + top damage unit per phase, worst loss), "Dòng thời
  gian" (one line per round), "Chi tiết vòng" (both boards, bench, shops, damage; opens on the worst
  loss; ← / →). Core: `match_timeline` (model), `match_timeline_parsing` + `_raw_models` (lenient:
  the recorder writes "" for unknown numbers; `me.health` = after the round; rolls = shops − 1),
  `match_timeline_summary` (pure; also the round notes added to "Phân tích"). Augments and win
  chances in the file are never read; opponents' boards live only in the HTTP cache, like the lobby.
- Shared: `ui_layout::underline_tab` / `underline_tab_strip` (also used by the comp detail tabs).
- `rank_emblem_cache` (core): rank emblems downloaded once to `icons/ranks/{big,small}/<tier>.png`
  (CommunityDragon 500px + MetaTFT CDN 80px; negative cache for a week) on a background task after
  a lookup; until then a coloured tier-initial badge shows.
- `player_style_tags` (core, pure): last 20 matches → sliders (forcing vs flexible by distinct meta
  comps / top trait, tank vs damage and AD vs AP by item `stat_line` keywords) + 4–7 tags
  (Linh Hoạt / Ép Bài, Đam Mê <trait>, Thắng Là Dễ, Nhà Vô Địch, Chuỗi Thắng / Thua, Trùm Cuối, Leo Rank).
- Tabs detail: clicking a match loads its lobby on demand
  (`match_detail`: MetaTFT `match_data_url`, https *.metatft.com only, 30-day cache) → "Phân tích"
  (`match_analysis`: level / items vs lobby avg, board strength rank = Σ cost × 3^(★−1), gold left,
  meta comp + missing units, contested count, carries' items vs `best_items`, rule notes) or
  "Phòng đấu" (8 boards, ranks; a name looks that player up on the match's own server). End-of-game
  data only (Riot's match JSON has no round-by-round economy / damage). Only the lobby is cached per
  match id; the player is found by puuid (renames) then Riot ID, and analyses are recomputed per
  looked-up player and on every new meta snapshot (comp indices change).
- `player_history_insights` (Insight tab, same filter): placement trend (rolling avg 5), streaks,
  best / worst game, comps played vs meta avg, placement by final level / stage / patch.
  `round_label`: rounds 1–4 = stage 1, then 7 per stage (34 → "6-2").
- Dev aids: `TFT_PLAYER_TAB=history|overview|insights`, `TFT_PLAYER_EXPAND=1|lobby|recap|timeline|round` (opens newest match). An open match is a modal over the page (`player_match_modal`: scrim, ✕ / Esc / click outside), not an expanded row.
- Follow ("Theo dõi", `followed_players_store` + `screens/player/player_follow_*`): ☆ next to
  "Tìm" follows the shown profile (max 12). Only (region, Riot ID) is saved
  (`followed-players.json`); the "Đang theo dõi" cards (rank, last 8 placements, LP ± of the last
  ranked game, last game time) are built in memory from `fetch_profile`, one player at a time
  (never in parallel), once on start (10-min cache reused) and on "Làm mới". Card → opens that
  profile; a lookup of a followed player refreshes its card for free.

- Search box dropdown (`player_search_history_*`, MetaTFT look: profile icon with rank-coloured ring, bold Riot ID, server + rank in the tier colour, rows split by lines): owner first ("Bạn"), then MRU history (`tft_core::player_search_history_store`, `player-search-history.json`, 20 max, recorded on every successful profile load with rank + profile icon), followed players (★) and debounced (400 ms, cached) `player_search::search_players` suggestions. Rows saved without rank / icon are looked up by name in the background (6 per opening, once per run) and written back. Opens on focus / typing / ↓, ↑↓ Enter Esc via captured input actions, closes on blur / outside click. Dev aid `TFT_PLAYER_SHOW_HISTORY=1` opens it (empty box when nothing is auto-loaded).
- Match actions (`player_match_actions`, `player_match_summary_text` - pure, tested): copy summary / match id, open MetaTFT profile, "Hỏi AI phân tích trận" -> `NavTarget::AskAi(prompt)` -> `AppRoot::go_to` opens the chat and calls `ChatSidebar::draft_prompt` (`chat_prompt_draft.rs`): the prompt goes in the input, below any typed text, and is never sent by the app.

## Match-history analysis (`player_coaching_*`, core only)

No page of its own (the Coaching page was removed 2026-12-10: the owner wants AI chat instead).
Used by the chat's `get_player_history` tool and the Player page (`match_analysis`,
`player_history_insights` use `match_meta_comp`).
- `player_coaching_analysis::analyze` (pure): placements, LP trend, each board → meta comp by
  unit overlap (≥ 50% of the comp's units), avg place vs meta, final level top4/bot4, empty slots,
  2★ share, loose components, carry builds vs the champion's most played items (Thief's Gloves skipped).
- `player_coaching_tips`: relative-threshold rules → Vietnamese tips (warnings → suggestions → strengths).

## Xếp đội hình (`team_planner_*`, `screens/builder_screen.rs` + `screens/builder/*`)

Like MetaTFT's team builder. `tft_core::team_planner_board::TeamBoard`: 4 × 7 hexes (row 0 =
front), each `PlacedUnit { unit, star 1-3, items ≤ 3 }`; add = first empty hex, move = swap,
emblems add their trait (`DA_X_Emblem` → `DA_X`, else by name) via
`team_builder::active_traits_with_extra`. Share code `cell:unit:star:item,item;…` (copy / paste via
clipboard). `team_planner_store`: current board + named saves in `team-planner.json`.
UI: canvas-drawn pointy-top hexes (cost-coloured edge, selected = accent), drag & drop with
`DragUnit` / `DragItem` payloads (pool → hex, hex → hex swap, hex → pool removes, item → unit);
click selects / raises stars, right-click removes, item icon click removes it. Trait panel with
bronze / silver / gold / prismatic badges and breakpoints, closest meta comps (`comp_suggester`)
beside the board or below it when the page is narrow (page width measured while painting).
`BuilderScreen::load_board(units, emblems)` lets other pages open a board here.

## Lõi (`screens/augments_screen.rs` + `screens/augments/*`, `augment_icon_tint`, `augment_related_comps`)

MetaTFT layout: rows per tier (MetaTFT's own tier colours, silver → gold → prismatic inside a
row) or per rarity ("Theo nâng cấp"), rarity badges (MetaTFT's `missing-t1..3.png`), search,
detail panel. Icons tinted like MetaTFT's CSS (red channel × silver / gold gradient, or the
prismatic texture `tiers/tier3.png` darkened 12%); the CDN art is opaque black, so alpha comes
from brightness. Built once off the UI thread into `icons/augments_tinted/<stem>_<rarity>_v2.png`.
"Hợp đội hình nào" = traits / champions named in the augment's own text → meta comps playing
them; never augment win rates / placements. **Policy decision (user, Dec 2026, after being told about Riot's in-match augment-stats policy):** MetaTFT web data about augments may be shown, "đầy đủ như MetaTFT": the global tier list and, per comp, the pro-picked tier (see "Lõi khuyên dùng"). MetaTFT itself publishes no per-comp augment placement / pick rate (`comp_details.augments` is one anonymous row, `top_augments` of `comps_data` is empty), so none is shown or invented. Still excluded: anything read from the live game (GEP) and match / profile augments.

### Lõi khuyên dùng (per comp)
Source: `comp_details.results.proComps[].content.content` (no extra request, cached with the comp detail, 3 h): the guide's
`variations[]` entry with `type: "tierlist"` and a title containing "augment" (tiers S-D, items `{apiName, type: "augment"}`)
plus the guide's own `augments[]` (core augments the comp is built around, shown as "★ Cốt lõi"). MetaTFT's
`tft-comps-api/comp_augment_tiers` (all clusters, S/A only; `?cluster_id=` answers 500) carries the same curated lists and
is what the web client's augment assistant uses; it is not fetched. `tft_core::comp_augments` merges the guides (best tier
per id, featured first); `CompDetails::augments` = result (≈ 24 of 32 comps have one). UI: "Lõi" column right of the
first detail tab (top 4 icons + tier, entity hover card), table in "Lõi & Ghi chú pro" tab (icon, name, description, tier),
chips in the playbook modal's Đầu trận card. AI: `get_comp_details.recommended_augments` (`[{name, tier}]`, "core" = featured).

## Mở khóa Smeech (`trait_unlock_planner`, `screens/smeech_unlock_screen.rs` + `screens/smeech_unlock/*`)

Goal read from the data, not hardcoded: the champion whose `unlock` has a level requirement and a
condition "Kích hoạt N tộc/hệ…" (Set 19: Smeech, level 9, 9 traits). A trait counts unless it is
unique (only breakpoint 1) or has no breakpoints (R&B / Heartsteel at 1 count, as on DataTFT).
Beam search (width 1500, `u128` board masks, ~0.2 s release) over the shop pool (≤ 5 cost, minus
the goal champion, optional "bỏ 4 / 5 vàng", "bỏ tướng cần mở khóa"), always keeping the pinned
champions (e.g. Lucian + Bard); emblems add 1 to their trait when a champion lacking it can wear
it. Results: fewest champions to add, then more active traits, then cheaper; complete boards plus
one filler are skipped; search stops one size past the smallest complete board. Runs off the UI
thread (stale results dropped by generation). UI: picker panel left ("Đã chọn" chips, "Lấy từ
Xếp đội hình", Tướng / Ấn tabs with one search, exclusions), results right (each scrolls on its
own); cards split "Đã có" / "Cần thêm", clicking a suggested champion pins it. "Mở trong Xếp đội
hình" loads the board + emblems into the builder. Dev: `TFT_SMEECH_PINS=Lucian,Bard`.
## AI chat panel (`llm_chat_*`, `player_search`, `chat_image_encoding`, `tft-app/src/chat_sidebar/`)

- Right panel beside any page (Ctrl+L / header ✦ button, open state in `ui_prefs.chat_open`).
  Owner's own OpenAI-compatible provider (`llm-settings.json`: `base_url`, `model`, `api_key_protected`,
  `owner_riot_id`; the key is DPAPI-encrypted for the Windows user, an older plain `api_key` is
  migrated on first load; `TFT_LLM_API_KEY` overrides the key; key only over https or to localhost).
  The model must support `tools`; images need a vision model.
- Agent harness. One turn (`llm_chat_agent_loop::run_chat_turn`, background thread): system
  prompt (`llm_chat_tools::ChatTools`) + history + tool schemas → `POST {base}/chat/completions`;
  every `tool_calls` entry runs locally and goes back as a `tool` message; ≤ 6 tool rounds, then one
  request with `tool_choice: "none"`. Tool labels stream to the panel ("↳ Tải lịch sử đấu của anh");
  "Dừng" sets a cancel flag checked before each request / tool call. Answers render as markdown.
- Tool registry (`llm_chat_tool_registry`): trait `ChatTool { name, description, parameters(ctx),
  label(args), run(ctx, args) }`, `ToolContext { Arc<MetaSnapshot>, PlayerContext }`,
  `default_registry()`. **New tool** = implement `ChatTool` in a `llm_chat_tool_*.rs` file and add
  one `.register(...)` line; schemas, dispatch and UI labels follow. Built-in tools:
  - `find_comps_for_components` (starting-components finder; component names offered as an enum)
  - `suggest_comps_for_board` (units/stars/items/bench/stage → `comp_suggester`, missing units,
    item plan, active traits — for described or screenshotted boards)
  - `list_meta_comps`, `get_comp_details`, `get_meta_shift` (in-patch trends + previous-patch diff)
  - `get_comp_details` also returns `recommended_augments` (MetaTFT pro tiers, no numbers)
  - `get_entity_stats` (champion / item / trait-tier placement stats; no augment kind)
  - `explore_combination` (`llm_chat_tool_explorer`): the Khám phá page for the model — champions (min star), items (optionally on a
    champion), traits (`min_units` → breakpoint tier and above), level, `board_size` → same `fetch_explorer`; an item holder becomes a champion condition, duplicate items / `count` = copies; returns `query_understood_as` (resolved names), overall stats,
    best champions / items / traits to add, item sets, exact boards (off-meta comps), meta comps of the sample (8 rows each) and
    `breakdown` (`extra_traits` default / `level` / `server` / `rank`, the last two with popularity)
  - `lookup_game_entities` (champion / item / trait / augment by VN or EN name — augments: name,
    desc, rarity, MetaTFT curated tier label only, never win rates / placements)
  - `get_player_history` ("me" = `owner_riot_id` or last searched player; `Tên#TAG` + server, "NA"
    → `NA1`; a bare name → MetaTFT `public/search/<name>%23`, one hit in the region is used,
    several → list for the owner to pick) → coaching report + rule tips + last N boards
  - `search_players` (namesakes with server, rank, games).
- Earlier turns' tool results are cut to 1500 chars when re-sent (context stays bounded).
- Self-improving agent: skills (`agent_skills_store`, `agent-skills/<slug>.md` with name /
  description header; 3 defaults seeded on first run: chon-loi, phan-tich-lich-su-dau, do-khoi-dau)
  and memory (`agent_memory_store`, `agent-memory.json`, ≤ 60 × 300 chars). The system prompt lists
  every skill (name + description) and every memory (with id); tools `read_skill`, `write_skill`,
  `save_memory`, `forget_memory` (`llm_chat_tool_skills_memory`). The panel's ⚑ view lists both
  with delete buttons.
- Chat history (`chat_history_store`, `chats/<id>.json`, ≤ 100 kept): saved after every turn
  (wire messages without image data + shown entries); the ⏱ view opens (continues) or deletes one.
- Icons in answers (`chat_answer_icons`): the prompt asks for entity names in **bold**; the shown
  copy gets `![](tft-icon:<kind>/<stem>)` before each bold champion / item / trait / augment name
  whose icon is on disk; the chat's markdown `image_source` resolves it to a cached 20px PNG.
- Layout (`app_root_panel_resize.rs`): sidebar right edge and chat left edge are drag handles
  (`gpui_component::resizable::resize_handle`); widths in `ui_prefs.{sidebar,chat}_width`,
  double-click resets, dragging the sidebar below ~100px collapses it to icons.
- Screenshots: Ctrl+V (clipboard image or copied image files) or the picker; decoded, long edge
  ≤ 1568 px, JPEG q85 → `data:` URL. Only the last 2 user messages keep their images in later turns.
- Privacy: the conversation (incl. other players' public MetaTFT history the owner asks about and
  pasted screenshots) goes only to the configured provider; nothing is stored on disk.

## Alt-tab lookup UX

- App hotkey (global, default Alt+Q): show the app and open quick search / minimize back to the game; during a match it shows / hides the app over the game (`in_game_mode`).
- Pinned hotkey (global, default Alt+W): show / hide the pinned-comps mini window (`global_hotkey.rs`).
- Both are rebindable or can be turned off in Cài đặt > Phím tắt (see Settings).
- Quick search (`command_palette.rs`, Ctrl+K / Ctrl+F / header box): comps, champions, items
  (also by component names), traits, augments, pages; accent-insensitive (`tft_core::text_search`).
- Shortcuts (`app_shortcuts.rs`): Ctrl+1..9, Ctrl+0 pages (cursor lands in the page search),
  Alt+1..5 comp
  detail tabs, Alt+Left / mouse Back, Ctrl+B sidebar, Ctrl+L AI chat, Ctrl+P pin on top, Ctrl+R refresh, Esc.
- Cross-links: `app_navigation::navigate(NavTarget)`; every page has `focus_*` + `focus_search`.
- Hover cards (`entity_hover_card.rs`): champion (ability with per-star numbers, base stats, meta,
  best items), item (stat line, description, recipe / builds-into), trait (effects per breakpoint),
  augment (rarity, tier, description). Data resolved in `meta_snapshot_builder.rs`.
- Remembered UI state (`ui_prefs.rs`): page, theme, sidebar, pin, window bounds, pinned comps,
  mini window position, chat panel open. Narrow windows
  (< 1100px, not counting the 400px chat panel) auto-collapse the sidebar and drop secondary table columns; comps stack < 820px.
- Dev aids for screenshots (no mouse/keyboard): `TFT_START_TAB`, `TFT_COMP_TAB`,
  `TFT_PALETTE_QUERY`, `TFT_OPEN_COMP`, `TFT_CARD_PREVIEW=champion:DA_Jhin19,item:DA_InfinityEdge`.
- Screenshots never disturb the player (they may be in a ranked game): only via
  `scripts/capture-offscreen.ps1 -Tab player [-Ticks 12] [-Size 1400x1000]` (debug build). It sets
  `TFT_CAPTURE=1` (`offscreen_capture_mode.rs`): window created hidden + unfocused, then moved left
  of all monitors as a no-activate tool window (no taskbar, no global hotkeys), captured with
  `PrintWindow`; scrolling is a posted `WM_MOUSEWHEEL` (cursor never moves). A watchdog kills the
  app if any of its windows overlaps a monitor. Use `TFT_CACHE_DIR` = a copy of the cache so prefs
  stay untouched. Never use SendKeys / computer-use / on-screen windows for checks.

## Comps page (`screens/comps_screen.rs`, `screens/comps/*`) — MetaTFT-style list

One full-width list of fixed-height rows; a row opens the comp's "Triển khai" modal (see Comp detail). Layout (top to bottom): header (`page_header.rs`: "Đội hình mạnh nhất", "Cập
nhật" / "Trận phân tích" box) -> one filter row (`filter_toolbar.rs`: "Bộ lọc ▾ (n)", data dropdowns
**Chế độ · Patch · Số ngày · Rank** (`data_filter_row.rs`; every choice shows its game count, Số ngày 1-7, Rank = MetaTFT's
checkbox list with emblems that stays open while ticking, hidden in Double Up), "Tình huống" toggle (MetaTFT's
"Situational": comps whose name holds an augment, e.g. `DA_Sett19_HeroAugment`, or that hold an emblem on >= 50% of boards —
`meta_snapshot_builder::is_situational`; clusters with `max(centroid) < 1` are never listed), "N đội hình", "Sắp xếp: Hạng TB ▾"
+ ↑/↓ direction chip, "Lọc đội hình" search) -> optional filter panel + slim "Đang lọc:" chips
(`quick_filter_panel.rs`) -> list area.
- **Shared data filter**: the dropdowns edit the SAME global `StatsFilter` as the shell chip
  (`stats_filter_bar.rs`, now hidden on the comps page, still used by Tướng / Trang bị / Tộc hệ; its summary adds
  the mode when not Ranked). A pick sends `NavTarget::SetStatsFilter(f)` -> `AppRoot::set_filter` (300 ms debounce,
  refetch) -> `sync_comps_filter` pushes `(filter, GamesSummary)` back via `CompsScreen::set_data_filter`
  (also on startup, on games-summary arrival and on a failed refetch). Menus are `deferred` absolute lists
  closed by outside click / Esc; the Rank chip shows a small emblem from `rank_emblem_cache` (downloaded once in
  the background). Non-current patches never feed `previous_patch_snapshot_store`.
- **Row** (`comp_row.rs`, `comp_row_parts.rs`, `comp_row_units.rs`): tier-coloured bar + badge, title + trend,
  levelling chip, difficulty chip, lock count; trait badges over units; stat columns; MetaTFT-style icon actions at the
  top right: copy share code + import into Xếp đội hình (`comp_row_board_actions.rs`, board from
  `tft_core::team_planner_comp_board::comp_board`: hexes of "Bố Trí Đội Hình" (`board_layout`, details
  loaded first if missing), else row order; 3★/2★, carry items), copy the game's Team Planner code
  (`riot_planner_code_copy.rs`, also in the modal header, the pinned strip and the builder toolbar; format in
  `tft_core::riot_team_planner_code`, per-unit id = lookup `codeValue` -> `UnitInfo::planner_code`), ask AI
  (`ask_ai_prompt.rs`), pin; chevron › at the bottom right on one-line rows. `selected` = keyboard cursor / last opened (accent border). List width
  is measured by a `canvas` (`area_width`) for one-line vs two-line rows.
- **Detail tabs** (shown in the "Triển khai" modal): underline-style tab strip (`detail_tabs.rs`, labels as MetaTFT VN,
  Alt+1..5 / `TFT_COMP_TAB=0..4`): Tùy Chọn & Bắt Đầu (`tab_options*.rs`, two columns: left = level tabs "Đầu Trận / Cấp N share"
  + scrolling board list (Cấp pill, portraits with stars / items / lock, big stat), right = "Bố Trí Đội Hình"
  hex board, "Lên Cấp" steps (level, round, avg rerolls from `CompDetails::avg_rerolls` = `rerolls / matches`,
  hidden under 0.5) and "Ưu Tiên Vòng Đi Chợ" with ×N badges; far right a narrow "Lõi" column of the top 4
  recommended augments; level tabs only for levels ≤ 10 with boards) · Tướng & Trang Bị (`tab_units.rs`) · Tộc/Hệ & Số
  Liệu · Lõi & Ghi chú pro (augment table, then guides) · Khắc Chế.
- **Hex board** (`comp_playbook_modal/hex_board.rs`): real pointy-top hexagons
  (4+ rows x 7, odd rows from the back shifted half a hex). GPUI cannot clip an image to a polygon, so the portrait
  fills the hex box and a `canvas` paints the 4 outside corners in the panel colour plus a cost-coloured outline.
- **Comp title** (`meta_snapshot_builder::comp_title`): MetaTFT's web client (`get_title`) joins the cluster's
  `name` parts (`[{name,type:trait|unit}]`, trait first then the main carry) by their localized trait / unit names;
  the Vietnamese client reverses them ("Ashe Dũng Sĩ", English: "Juggernaut Ashe"). Without `name` we fall back to
  `name_string` minus `*_HeroAugment` tokens. Comp ids (cluster ids) are unchanged; `SNAPSHOT_FORMAT_VERSION` = 7.
- **Interaction** (`list_navigation.rs`): row click / Enter / Shift+Enter select the row and send
  `NavTarget::Comp` (playbook modal); a click moves focus to the search box so keys work. Esc closes
  suggestions, then sort list, then data menu. Up/Down move the cursor. `focus_comp` (target of
  `NavTarget::CompOnPage`, "Xem trên trang Đội hình") clears hiding filters, selects and `scroll_to_item`s the row.
- **AI lock** (`ai_ready_gate.rs`): GPUI global set by `ChatSidebar` from `LlmSettings::is_configured()` (http(s)
  Base URL with a host + model; key optional) on load and on save. Unconfigured: the chat panel shows only an
  empty state ("Cấu hình AI" -> Cài đặt › Trợ lý AI) over a disabled composer; every "Hỏi AI" button is dimmed
  with the tooltip "Cần cấu hình AI trong Cài đặt", and `NavTarget::AskAi` opens the AI settings instead.
  Saving valid settings unlocks everything without a restart.
- **Hỏi AI**: `NavTarget::AskAi(comp_ask_ai_prompt(title, id))` -> chat opens with the prompt in its input (not sent). The prompt names the
  default skill `huong-dan-doi-hinh` (`tft-core/src/default_agent_skills/`, seeded once via `DEFAULT_SKILLS`) and
  `get_comp_details` (arg `name`).
- Search (`list_model::search_key`, accent-insensitive) matches comp title + unit names + carry item names + trait
  names. The filtered + sorted `view` is cached and rebuilt only on snapshot / search / sort key / sort direction /
  quick filter / "Tình huống" changes.
- Search suggestions (MetaTFT parity; `comp_search_dropdown.rs` draws, `search_suggestion.rs` holds state,
  `tft-core/comp_search_suggest.rs` matches + counts): wider input with a search icon, placeholder
  "Tìm đội hình, tướng, tộc/hệ, trang bị, lõi…". From 1 typed character a dropdown lists up to 5 per section
  (Đội hình, Tướng, Tộc/Hệ, Trang bị incl. emblems + components, Lõi) whose name or a later word starts with the
  text (accent-insensitive). Entity rows show "N đội hình" (comps passing the current quick filter; 0 = hidden;
  entities already chips are hidden). Candidates = what the meta comps use; augments only from loaded details.
  Up/Down/Enter act on the dropdown (Enter = highlighted row), hover highlights, click applies; Esc and outside
  click close it (Esc order: suggestions, sort list, data menu). A comp row opens the modal; an entity
  row becomes a removable chip in `quick` (shown by "Đang lọc:"), empties the box and keeps focus; Backspace in
  an empty box drops the last chip. Without a pick the text is still the plain substring search.
- Quick filter: `CompsScreen::quick` (`comp_quick_filter::CompQuickFilter`; `quick_filter_state.rs`).
  Hạng / Lên cấp / Độ khó: several picks = one of them. Tướng mở khóa: Không cần or Có. Champions, traits, items,
  held components and augments: a comp must have every pick (AND). `apply_quick_filter` (target of
  `NavTarget::CompsFiltered`) replaces the filter and clears the search.
- What a comp can match (`tft-core/comp_filter_facts.rs`, `CompsScreen::facts`; shared by filter, panel and search
  suggestions, rebuilt per snapshot and per loaded detail):
  - Items: the carries' main builds + the carries' best builds of the detail; artifacts, radiants, emblems and
    special items count on any unit (`CompDetails::build_items`). Standard items on non-carries do not count:
    nearly every comp has nearly all of them.
  - Augments: the pro guides' augments (MetaTFT tags only comps with a guide) + augments whose text names an active
    trait of the comp, or, when they name no trait, one of its champions. No augment statistics.
  - Details of all comps are prefetched, situational ones last; the panel says how many are still loading.
- "Bộ lọc" panel (`quick_filter_panel.rs`): a line of joined toggles (levelling options are read from the data:
  Reroll 5-7, Fast 8-9, Standard), then tabs Tướng / Tộc/Hệ / Trang bị / Lõi (`quick_filter_picker.rs`).
  - Choices = what the meta comps use, grouped by `comp_filter_facets.rs`: cost; Mảnh đồ / Thành phẩm / Ấn /
    Tạo Tác / Ánh Sáng / Khác; Bạc / Vàng / Kim Cương. Order is fixed while filtering.
  - Champions and items are icon tiles (details on hover); traits and augments show name + number of comps.
  - A choice that no remaining comp has is dimmed and not clickable.
  - The search box looks through all four tabs at once; choosing a tab clears it.
  - The choices scroll inside the panel; its height follows the window so the list stays visible.
- "Đang lọc:" chips: `quick_filter_active_chips.rs`.
- Other pages link in with `comps_screen::comps_link_button` (`hub_row_parts.rs`). Rows show a lock badge when N
  units need unlocking.
- Dev hooks: `TFT_COMPS_FILTER=unit:ID,trait:ID,item:ID,comp:ID,aug:ID,tier:S,plan:Fast 8,diff:easy|medium|hard,unlock:none|has`,
  `TFT_COMPS_FILTER_OPEN=1`, `TFT_COMPS_FILTER_TAB=unit|trait|item|augment`, `TFT_COMPS_FILTER_QUERY=<text>`,
  `TFT_COMPS_MENU=queue|patch|days|rank` (open that data dropdown), `TFT_COMP_TAB`.

## Rules kept (Riot / Overwolf)

- No game memory reading; live data only via Overwolf GEP.
- No augment data from GEP (bridge never requests the `augments` feature); augment tier list only on its own out-of-game page.
- No opponent data: `opponent_board_pieces`, other players' `item_bench`, roster are ignored (`gep_player_state.rs`).
- Bridge server binds to 127.0.0.1 only.

## Tools page ("Công cụ")

- `tft-core/src/shop_odds_calculator.rs`: per-set constants `SHOP_ODDS` (level x cost %), `POOL_COPIES`
  (30/25/18/10/9) and an exact DP (`roll_distribution`): per roll 5 slots filled without replacement
  (slot chance = tier odds x target left / tier pool left), every seen copy is bought. Gives
  P(>=n copies), expected copies, P(complete 2*/3*). `level_xp_calculator.rs`: `XP_TO_NEXT` table,
  `xp_to_reach`, `gold_for_xp` (4 gold = 4 XP, +2 passive XP/round).
- `tft-app/src/screens/tools_screen.rs` (state, steppers via `Field`) + `screens/tools/` (odds table,
  roll panel with accent-insensitive champion picker, XP panel). Champions per cost come from
  `MetaSnapshot::champion_pool()`; 6+ cost units are excluded from odds.
- Data: MetaTFT lookup has `poolCount` per unit (matches POOL_COPIES) but no shop odds / XP table, and
  `UnitInfo` does not carry `poolCount`, so odds, pool copies and XP are hard-coded (update per set).
- Dev aid: `TFT_TOOLS_PRESET="champ=Kayle;level=9;gold=50;mine=2;others=3;taken=10;xplevel=6;xp=10;rounds=2"`
  with `TFT_START_TAB=tools`.

## Dev

- `cargo test -p tft-core` (`-- --include-ignored` also hits the live APIs).
- `cargo run -p tft-app`; `TFT_START_TAB=<comps|units|items|augments|traits|recipes|builder|player|starter|metashift|live>` opens a page,
  `TFT_COMP_TAB=0..4` opens a comp detail tab, `TFT_CHAT_ASK=<question>` (+ optional
  `TFT_CHAT_IMAGE=<file>`) sends one chat message once the meta loads (dev aids for screenshots;
  pair with `TFT_CACHE_DIR` to use a throwaway config).
- Live chat check against the owner's provider: `cargo test -p tft-core --test llm_chat_requests
  -- --ignored --nocapture` (`TFT_CHAT_Q` = question).
- Overwolf bridge setup: see `deployment-guide.md`.
- App icon: `crates/tft-app/resources/app-icon.ico` (16–256 px, made from `app-icon.png`, original
  art generated with Codex CLI) is embedded as icon resource ID 1 by `build.rs` (`embed-resource`,
  needs the Windows SDK `rc.exe`). GPUI loads ID 1 for its window class, so the same icon is used
  for the exe, the window, the taskbar and Alt+Tab. To change it, replace the `.ico` and rebuild.
- Release builds use the GUI subsystem (no console; `eprintln` logs only show in debug builds).
  `single_instance_guard`: a 2nd launch focuses the running window and exits (named mutex; skipped
  when `TFT_CACHE_DIR` is set, so off-screen captures can run next to the owner's app).
