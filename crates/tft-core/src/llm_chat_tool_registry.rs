//! The AI chat's tool harness: every tool is one `ChatTool` (name, description, JSON-schema
//! parameters, progress label, `run`), collected in a `ToolRegistry`. Adding a capability =
//! implement `ChatTool` in a `llm_chat_tool_*` file and register it in `default_registry`; the
//! schemas sent to the model, the dispatcher and the UI labels all come from the registry.

use crate::llm_chat_tool_player::PlayerContext;
use crate::meta_snapshot::MetaSnapshot;
use anyhow::{Result, anyhow};
use serde_json::{Value, json};
use std::sync::Arc;

/// What tools can read. `Send + Sync`: a chat turn runs on a background thread.
#[derive(Clone)]
pub struct ToolContext {
    pub snapshot: Arc<MetaSnapshot>,
    pub player: PlayerContext,
}

/// One function the model may call.
pub trait ChatTool: Send + Sync {
    /// Function name the model calls (snake_case, unique in the registry).
    fn name(&self) -> &'static str;
    /// When / why to call it (Vietnamese, read by the model).
    fn description(&self) -> &'static str;
    /// JSON schema of the arguments object (may use the snapshot, e.g. enums of names).
    fn parameters(&self, ctx: &ToolContext) -> Value;
    /// Short Vietnamese status shown while it runs ("Tải lịch sử đấu của anh").
    fn label(&self, args: &Value) -> String;
    /// The result sent back to the model. Blocking (may hit MetaTFT through the HTTP cache).
    fn run(&self, ctx: &ToolContext, args: &Value) -> Result<Value>;
}

#[derive(Default)]
pub struct ToolRegistry {
    tools: Vec<Box<dyn ChatTool>>,
}

impl ToolRegistry {
    /// Adds a tool; a later tool with the same name replaces the earlier one.
    pub fn register(&mut self, tool: Box<dyn ChatTool>) -> &mut Self {
        self.tools.retain(|t| t.name() != tool.name());
        self.tools.push(tool);
        self
    }

    pub fn names(&self) -> Vec<&'static str> {
        self.tools.iter().map(|t| t.name()).collect()
    }

    fn get(&self, name: &str) -> Option<&dyn ChatTool> {
        self.tools.iter().find(|t| t.name() == name).map(|t| t.as_ref())
    }

    /// OpenAI `tools` array.
    pub fn definitions(&self, ctx: &ToolContext) -> Value {
        Value::Array(
            self.tools
                .iter()
                .map(|t| json!({"type": "function", "function": {"name": t.name(), "description": t.description(), "parameters": t.parameters(ctx)}}))
                .collect(),
        )
    }

    pub fn label(&self, name: &str, args: &Value) -> String {
        self.get(name).map_or_else(|| format!("Chạy công cụ {name}"), |t| t.label(args))
    }

    pub fn run(&self, ctx: &ToolContext, name: &str, args: &Value) -> Result<Value> {
        self.get(name).ok_or_else(|| anyhow!("Không có công cụ {name}"))?.run(ctx, args)
    }
}

/// Every built-in tool, in the order the model sees them.
pub fn default_registry() -> ToolRegistry {
    use crate::{llm_chat_tool_board as board, llm_chat_tool_lookup as lookup, llm_chat_tool_meta as meta};
    use crate::{llm_chat_tool_meta_shift as shift, llm_chat_tool_player_tools as player, llm_chat_tool_stats as stats};
    use crate::llm_chat_tool_skills_memory as self_improve;
    let mut registry = ToolRegistry::default();
    registry
        .register(Box::new(meta::FindCompsForComponents))
        .register(Box::new(board::SuggestCompsForBoard))
        .register(Box::new(crate::llm_chat_tool_team_save::SaveTeamComp))
        .register(Box::new(meta::ListMetaComps))
        .register(Box::new(meta::GetCompDetails))
        .register(Box::new(shift::GetMetaShift))
        .register(Box::new(stats::GetEntityStats))
        .register(Box::new(crate::llm_chat_tool_explorer::ExploreCombination))
        .register(Box::new(lookup::LookupGameEntities))
        .register(Box::new(player::GetPlayerHistory))
        .register(Box::new(crate::llm_chat_tool_match::GetMatchDetail))
        .register(Box::new(crate::llm_chat_tool_match_rounds::GetMatchRounds))
        .register(Box::new(player::SearchPlayers))
        .register(Box::new(player::ListFollowedPlayers))
        .register(Box::new(self_improve::ReadSkill))
        .register(Box::new(self_improve::WriteSkill))
        .register(Box::new(self_improve::SaveMemory))
        .register(Box::new(self_improve::ForgetMemory));
    registry
}

/// `args[key]` as a list of strings (missing → empty).
pub(crate) fn string_list(args: &Value, key: &str) -> Vec<String> {
    args[key].as_array().map(|a| a.iter().filter_map(|v| v.as_str()).map(str::to_string).collect()).unwrap_or_default()
}
