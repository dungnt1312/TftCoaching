//! OpenAI-compatible Chat Completions wire format for the AI chat: messages stay plain JSON
//! (`{"role", "content", "tool_calls", "tool_call_id"}`) so any provider that speaks the standard
//! works. One blocking POST per call — run off the UI thread.

use crate::http_body_limit::{MAX_LLM_RESPONSE_BYTES, read_body_capped};
use crate::llm_provider_settings::LlmSettings;
use anyhow::{Context, Result, anyhow};
use serde_json::{Value, json};
use std::time::Duration;

/// Screenshots are re-sent with every later turn; only the newest ones are worth that cost.
pub const KEEP_IMAGES_OF_LAST_USER_MESSAGES: usize = 2;
const IMAGE_DROPPED_NOTE: &str = "[ảnh đã gửi ở tin nhắn trước]";

/// A user message: plain text, or text + image parts (`data:` URLs) when images are attached.
pub fn user_message(text: &str, image_data_urls: &[String]) -> Value {
    if image_data_urls.is_empty() {
        return json!({"role": "user", "content": text});
    }
    let mut parts = vec![json!({"type": "text", "text": if text.trim().is_empty() { "(xem ảnh)" } else { text }})];
    parts.extend(image_data_urls.iter().map(|url| json!({"type": "image_url", "image_url": {"url": url}})));
    json!({"role": "user", "content": parts})
}

/// Text of a message's `content` (string, or the text parts of an array).
pub fn message_text(message: &Value) -> String {
    match &message["content"] {
        Value::String(s) => s.trim().to_string(),
        Value::Array(parts) => parts.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join("\n").trim().to_string(),
        _ => String::new(),
    }
}

/// History with image parts kept only on the last `KEEP_IMAGES_OF_LAST_USER_MESSAGES` user
/// messages; older ones become a short note so the model still knows an image was there.
pub fn prune_old_images(history: &[Value]) -> Vec<Value> {
    let mut seen_user = 0;
    let mut out: Vec<Value> = history.to_vec();
    for message in out.iter_mut().rev().filter(|m| m["role"] == "user") {
        seen_user += 1;
        if seen_user <= KEEP_IMAGES_OF_LAST_USER_MESSAGES {
            continue;
        }
        if let Value::Array(parts) = &message["content"] {
            if parts.iter().any(|p| p["type"] == "image_url") {
                let text = format!("{} {IMAGE_DROPPED_NOTE}", message_text(message));
                message["content"] = Value::String(text.trim().to_string());
            }
        }
    }
    out
}

/// Tool results of earlier turns (before the last user message) cut to this many characters: the
/// model already answered from them, and a long chat would otherwise outgrow its context.
pub const OLD_TOOL_RESULT_MAX_CHARS: usize = 1500;

/// `history` with old tool results shortened (the current turn's results stay whole).
pub fn shrink_old_tool_results(history: &[Value]) -> Vec<Value> {
    let last_user = history.iter().rposition(|m| m["role"] == "user").unwrap_or(0);
    let mut out = history.to_vec();
    for message in out[..last_user].iter_mut().filter(|m| m["role"] == "tool") {
        if let Some(text) = message["content"].as_str().filter(|t| t.chars().count() > OLD_TOOL_RESULT_MAX_CHARS) {
            let cut: String = text.chars().take(OLD_TOOL_RESULT_MAX_CHARS).collect();
            message["content"] = Value::String(format!("{cut}… [đã rút gọn]"));
        }
    }
    out
}

/// Request body: system prompt first, then the conversation; `tools` omitted when empty.
pub fn request_body(model: &str, system: &str, history: &[Value], tools: &Value) -> Value {
    let mut messages = vec![json!({"role": "system", "content": system})];
    messages.extend(prune_old_images(&shrink_old_tool_results(history)));
    let mut body = json!({"model": model.trim(), "messages": messages});
    if tools.as_array().is_some_and(|t| !t.is_empty()) {
        body["tools"] = tools.clone();
    }
    body
}

/// `choices[0]` of a response: the assistant message (normalized for re-sending) and the
/// finish reason. A content-filtered answer is an error.
pub fn assistant_reply(response: &Value) -> Result<(Value, String)> {
    let choice = response["choices"].get(0).ok_or_else(|| anyhow!("LLM không trả về câu trả lời nào"))?;
    let finish = choice["finish_reason"].as_str().unwrap_or("").to_string();
    if finish == "content_filter" {
        return Err(anyhow!("Nhà cung cấp LLM đã chặn câu trả lời (content_filter)"));
    }
    let raw = &choice["message"];
    let mut message = json!({"role": "assistant", "content": message_text(raw)});
    if let Some(calls) = raw["tool_calls"].as_array().filter(|c| !c.is_empty()) {
        message["tool_calls"] = Value::Array(calls.clone());
        // Some providers reject an empty text block next to tool calls; null is the standard form.
        if message["content"] == "" {
            message["content"] = Value::Null;
        }
    }
    Ok((message, finish))
}

/// POSTs one Chat Completions request to the owner's provider and returns the JSON response.
pub fn post_chat(settings: &LlmSettings, body: &Value) -> Result<Value> {
    anyhow::ensure!(settings.is_configured(), "Chưa cấu hình AI: nhập Base URL và Model trong Cài đặt › Trợ lý AI");
    let endpoint = settings.endpoint();
    // A slow answer may take minutes, but a host that never answers the connect is given up early.
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(crate::metatft_client::CONNECT_TIMEOUT)
        .timeout(Duration::from_secs(180))
        .build()
        .context("không tạo được HTTP client")?;
    let mut request = client.post(&endpoint).header("content-type", "application/json").body(body.to_string());
    let key = settings.effective_api_key();
    if !key.is_empty() {
        anyhow::ensure!(settings.key_transport_is_safe(), "Không gửi API key qua http:// không mã hóa: dùng https:// (http chỉ cho LLM chạy trên máy này)");
        request = request.bearer_auth(key);
    }
    // Only scheme + host in errors: the Base URL may carry a key (`?key=`, `user:pass@`) and reqwest
    // errors embed the full URL, so that URL is stripped from the error too.
    let response = request.send().map_err(|e| anyhow!("không kết nối được {}: {}", settings.endpoint_origin(), e.without_url()))?;
    let status = response.status();
    // Capped read; its error is already free of the URL (see `read_body_capped`).
    let raw = read_body_capped(response, MAX_LLM_RESPONSE_BYTES).context("không đọc được phản hồi của LLM")?;
    let reply: Value = serde_json::from_slice(&raw).map_err(|_| anyhow!("LLM trả về dữ liệu không phải JSON (HTTP {status}): kiểm tra Base URL"))?;
    if !status.is_success() {
        let message = reply["error"]["message"].as_str().or(reply["error"].as_str()).unwrap_or("lỗi không rõ");
        return Err(anyhow!("LLM lỗi HTTP {status}: {message}"));
    }
    Ok(reply)
}
