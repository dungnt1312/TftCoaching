//! The team builder's saved state in `%APPDATA%\TftCoaching\team-planner.json`: the board on
//! screen (restored on start) and the boards the owner saved by name. Boards of an older set
//! simply lose the units the current set does not have (see `team_planner_board::decode_board`).

use crate::meta_cache_store::cache_dir;
use crate::metatft_client::now_ms;
use crate::team_planner_board::TeamBoard;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

pub const MAX_SAVED_TEAMS: usize = 50;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedTeam {
    pub name: String,
    pub board: TeamBoard,
    pub saved_ms: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PlannerState {
    pub current: TeamBoard,
    /// Newest first.
    pub saved: Vec<SavedTeam>,
}

fn state_file() -> std::path::PathBuf {
    cache_dir().join("team-planner.json")
}

pub fn load_planner() -> PlannerState {
    let mut state: PlannerState = std::fs::read(state_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    state.current = state.current.normalized();
    for team in &mut state.saved {
        team.board = std::mem::take(&mut team.board).normalized();
    }
    state
}

pub fn save_planner(state: &PlannerState) -> Result<()> {
    std::fs::create_dir_all(cache_dir()).context("không tạo được thư mục dữ liệu")?;
    std::fs::write(state_file(), serde_json::to_vec(state)?).context("không ghi được team-planner.json")
}

/// Last write time of `team-planner.json` (the AI chat saves teams from another thread: the
/// builder compares this to know its saved list is stale). `None` when there is no file yet.
pub fn planner_file_stamp() -> Option<std::time::SystemTime> {
    std::fs::metadata(state_file()).and_then(|m| m.modified()).ok()
}

/// Read-modify-write of the saved list on disk (the file is the source of truth, so a team saved
/// by the AI chat is never lost to the builder's older in-memory copy). Returns the new list.
pub fn update_saved_teams(change: impl FnOnce(&mut PlannerState)) -> Result<Vec<SavedTeam>> {
    let mut state = load_planner();
    change(&mut state);
    save_planner(&state)?;
    Ok(state.saved)
}

impl PlannerState {
    /// Saves `board` under `name` (same name = overwrite), newest first, capped.
    pub fn save_team(&mut self, name: &str, board: &TeamBoard) {
        let name = name.trim();
        let name = if name.is_empty() { format!("Đội hình {}", self.saved.len() + 1) } else { name.to_string() };
        self.saved.retain(|t| t.name != name);
        self.saved.insert(0, SavedTeam { name, board: board.clone(), saved_ms: now_ms() });
        self.saved.truncate(MAX_SAVED_TEAMS);
    }

    pub fn delete_team(&mut self, name: &str) {
        self.saved.retain(|t| t.name != name);
    }
}
