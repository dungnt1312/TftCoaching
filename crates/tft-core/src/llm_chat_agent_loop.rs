//! One AI chat turn: send the conversation + tool schemas, run every tool call the model asks for,
//! feed the results back, repeat until it answers in text (at most `MAX_TOOL_ROUNDS` rounds, then
//! one last request with `tool_choice: "none"`). Blocking — run on a background thread.

use crate::llm_chat_protocol::{assistant_reply, message_text, post_chat, request_body};
use crate::llm_chat_tools::ChatTools;
use crate::llm_provider_settings::LlmSettings;
use anyhow::Result;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};

pub const MAX_TOOL_ROUNDS: usize = 6;
const CUT_OFF_NOTE: &str = "\n\n_(Câu trả lời bị cắt ngắn do giới hạn của nhà cung cấp.)_";

/// What a finished turn adds to the conversation.
#[derive(Debug, Clone)]
pub struct ChatTurn {
    /// Assistant + tool messages to append after the user's message (wire format, for later turns).
    pub new_messages: Vec<Value>,
    /// Final answer text (markdown).
    pub answer: String,
}

/// Error text of a turn stopped with `cancel` (the UI shows it as a note, not a failure).
pub const CANCELLED: &str = "Đã dừng";

/// `history` ends with the new user message. `on_step` gets a short label per tool call.
/// Setting `cancel` stops the turn before its next request / tool call (an in-flight request
/// finishes but its result is dropped).
pub fn run_chat_turn(settings: &LlmSettings, tools: &ChatTools, history: &[Value], on_step: &dyn Fn(String), cancel: &AtomicBool) -> Result<ChatTurn> {
    let stopped = || cancel.load(Ordering::Relaxed);
    let system = tools.system_prompt();
    let definitions = tools.definitions();
    let mut conversation = history.to_vec();
    let start = conversation.len();
    for round in 0..=MAX_TOOL_ROUNDS {
        anyhow::ensure!(!stopped(), CANCELLED);
        let last_round = round == MAX_TOOL_ROUNDS;
        let mut body = request_body(&settings.model, &system, &conversation, &definitions);
        if last_round {
            body["tool_choice"] = json!("none");
        }
        let (message, finish) = assistant_reply(&post_chat(settings, &body)?)?;
        let calls = message["tool_calls"].as_array().cloned().unwrap_or_default();
        if calls.is_empty() || last_round {
            let mut answer = message_text(&message);
            anyhow::ensure!(!answer.is_empty(), "LLM không trả về nội dung");
            conversation.push(json!({"role": "assistant", "content": answer.clone()}));
            if finish == "length" {
                answer.push_str(CUT_OFF_NOTE);
            }
            return Ok(ChatTurn { new_messages: conversation.split_off(start), answer });
        }
        conversation.push(message);
        for call in calls {
            anyhow::ensure!(!stopped(), CANCELLED);
            let id = call["id"].as_str().unwrap_or_default().to_string();
            let name = call["function"]["name"].as_str().unwrap_or_default().to_string();
            let args: Value = call["function"]["arguments"].as_str().and_then(|a| serde_json::from_str(a).ok()).unwrap_or_else(|| json!({}));
            on_step(tools.step_label(&name, &args));
            let result = tools.run(&name, &args).unwrap_or_else(|err| json!({"error": format!("{err:#}")}));
            conversation.push(json!({"role": "tool", "tool_call_id": id, "content": result.to_string()}));
        }
    }
    unreachable!("the last round always returns")
}
