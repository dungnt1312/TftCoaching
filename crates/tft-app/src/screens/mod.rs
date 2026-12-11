//! One view per sidebar page. Every screen exposes `new(window, cx)`, `set_snapshot(Rc<MetaSnapshot>, cx)`
//! and `Render`; `AppRoot` owns them and pushes each new meta snapshot.

pub mod augments_screen;
pub mod builder_screen;
pub mod comps_screen;
pub mod items_screen;
pub mod live_screen;
pub mod explorer_screen;
pub mod leaderboard_screen;
pub mod meta_shift_screen;
pub mod tools_screen;
pub mod starting_components_screen;
pub mod player_screen;
pub mod recipes_screen;
pub mod smeech_unlock_screen;
pub mod traits_screen;
pub mod units_screen;
