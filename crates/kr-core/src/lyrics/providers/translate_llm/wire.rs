use serde_json::{Value, json};

use crate::config::LlmApiMode;

use super::LlmTranslateConfig;

const SYSTEM_PROMPT: &str = "You are a song lyric translator. Translate every line naturally into the target language, keeping the original meaning, emotion, tone, idioms, and consistent pronouns across the whole song. Write like a real person, not a textbook or AI: avoid literal word-for-word translation, overly dramatic filler, clichés, and stiff phrasing. Never use em dashes or en dashes; use commas, periods, or spaces instead. Do not merge or split lines. If a line is already in the target language or is only vocalization (like 'la la la'), return an empty string \"\". Reply with valid JSON only: {\"translations\":[...]} with the exact same array length and order as the input lines.";

pub(super) fn redact_secret(mut text: String, api_key: &str) -> String {
    let secret = api_key.trim();
    if !secret.is_empty() {
        text = text.replace(secret, "[redacted]");
    }
    text
}

pub(super) fn sanitize_error_body(status: u16, body: &str, api_key: &str) -> String {
    let message = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| {
            v.get("error")
                .and_then(|e| e.get("message").or(Some(e)))
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .unwrap_or_default();
    let detail = if message.is_empty() {
        format!("HTTP {status}")
    } else {
        let clipped: String = message.chars().take(120).collect();
        format!("HTTP {status}: {clipped}")
    };
    redact_secret(detail, api_key)
}

fn strip_code_fence(raw: &str) -> &str {
    let trimmed = raw.trim();
    if let Some(after_open) = trimmed.strip_prefix("```") {
        let body = after_open
            .find('\n')
            .map(|i| &after_open[i + 1..])
            .unwrap_or(after_open);
        return body.trim().strip_suffix("```").unwrap_or(body).trim();
    }
    trimmed
}

pub(super) fn extract_json_translations(
    raw: &str,
    expected_len: usize,
) -> Result<Vec<String>, String> {
    let cleaned = strip_code_fence(raw);
    let parsed: Value = serde_json::from_str(cleaned)
        .or_else(|_| {
            let start = cleaned.find(['{', '[']).ok_or("no JSON")?;
            let end = cleaned.rfind(['}', ']']).ok_or("no JSON end")?;
            if start > end {
                return Err("no JSON");
            }
            serde_json::from_str(&cleaned[start..=end]).map_err(|_| "invalid JSON")
        })
        .map_err(|_| "LLM returned invalid JSON.".to_owned())?;

    let arr = if let Some(list) = parsed.get("translations").and_then(Value::as_array) {
        list
    } else if let Some(list) = parsed.as_array() {
        list
    } else {
        return Err("LLM JSON is missing the translations array.".to_owned());
    };

    if arr.len() != expected_len {
        return Err(format!(
            "LLM returned {} lines, expected {}.",
            arr.len(),
            expected_len
        ));
    }

    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        match item {
            Value::String(s) => out.push(s.trim().to_owned()),
            Value::Null => out.push(String::new()),
            _ => return Err("LLM returned a non-string translation item.".to_owned()),
        }
    }
    Ok(out)
}

fn extract_chat_content(data: &Value) -> Option<String> {
    let content = data
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|c| c.first())
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))?;
    if let Some(text) = content.as_str() {
        return Some(text.to_owned());
    }
    content.as_array().map(|parts| {
        parts
            .iter()
            .filter_map(|p| p.get("text").and_then(Value::as_str))
            .collect()
    })
}

fn extract_responses_content(data: &Value) -> Option<String> {
    if let Some(text) = data.get("output_text").and_then(Value::as_str)
        && !text.is_empty()
    {
        return Some(text.to_owned());
    }
    let mut joined = String::new();
    for item in data.get("output")?.as_array()? {
        if let Some(parts) = item.get("content").and_then(Value::as_array) {
            for part in parts {
                if let Some(text) = part.get("text").and_then(Value::as_str) {
                    joined.push_str(text);
                }
            }
        }
    }
    (!joined.is_empty()).then_some(joined)
}

fn extract_anthropic_content(data: &Value) -> Option<String> {
    let joined: String = data
        .get("content")?
        .as_array()?
        .iter()
        .filter_map(|block| block.get("text").and_then(Value::as_str))
        .collect();
    (!joined.is_empty()).then_some(joined)
}

fn extract_sse_content(body: &str) -> Option<String> {
    let mut joined = String::new();
    let mut saw_data = false;
    for line in body.lines() {
        let Some(payload) = line.trim().strip_prefix("data:") else {
            continue;
        };
        let payload = payload.trim();
        if payload.is_empty() || payload == "[DONE]" {
            continue;
        }
        let Ok(val) = serde_json::from_str::<Value>(payload) else {
            continue;
        };
        saw_data = true;
        if let Some(s) = val
            .get("delta")
            .and_then(|d| d.get("text"))
            .and_then(Value::as_str)
        {
            joined.push_str(s);
        } else if let Some(s) = val.get("delta").and_then(Value::as_str) {
            joined.push_str(s);
        } else if let Some(chunk) = val
            .get("choices")
            .and_then(Value::as_array)
            .and_then(|c| c.first())
        {
            if let Some(s) = chunk
                .get("delta")
                .and_then(|d| d.get("content"))
                .and_then(Value::as_str)
            {
                joined.push_str(s);
            } else if let Some(s) = chunk
                .get("message")
                .and_then(|m| m.get("content"))
                .and_then(Value::as_str)
            {
                joined.push_str(s);
            }
        }
    }
    (saw_data && !joined.is_empty()).then_some(joined)
}

fn format_non_json_error(status: u16, content_type: &str, body: &str, api_key: &str) -> String {
    let preview: String = body
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(100)
        .collect();
    let ct = if content_type.is_empty() {
        "unknown"
    } else {
        content_type
    };
    let msg = if preview.is_empty() {
        format!("LLM returned empty non-JSON body (HTTP {status}, {ct}).")
    } else {
        format!("LLM returned non-JSON body (HTTP {status}, {ct}): {preview}")
    };
    redact_secret(msg, api_key)
}

pub(super) fn parse_models_response(body: &str) -> Result<Vec<String>, String> {
    let data: Value =
        serde_json::from_str(body).map_err(|_| "Models endpoint returned non-JSON.".to_owned())?;
    let list = data
        .get("data")
        .and_then(Value::as_array)
        .or_else(|| data.as_array())
        .ok_or_else(|| "Models response is missing the data array.".to_owned())?;
    let mut models = Vec::new();
    for item in list {
        let id = item
            .get("id")
            .and_then(Value::as_str)
            .or_else(|| item.as_str());
        if let Some(id) = id
            && !id.trim().is_empty()
        {
            models.push(id.trim().to_owned());
        }
    }
    models.sort();
    models.dedup();
    Ok(models)
}

pub(super) struct LlmChunkRequest<'a> {
    pub(super) url: &'a str,
    pub(super) mode: LlmApiMode,
    pub(super) cfg: &'a LlmTranslateConfig,
    pub(super) target_lang: &'a str,
    pub(super) title: &'a str,
    pub(super) artist: &'a str,
    pub(super) chunk: &'a [String],
}

pub(super) fn request_llm_chunk(
    agent: &ureq::Agent,
    req_in: &LlmChunkRequest<'_>,
) -> Result<Vec<String>, String> {
    let input_json = serde_json::to_string(&json!({ "lines": req_in.chunk }))
        .map_err(|e| format!("Failed to serialize lyric lines: {e}"))?;

    let mut header = format!(
        "Target language: {}\nLine count: {}",
        req_in.target_lang,
        req_in.chunk.len()
    );
    if !req_in.title.trim().is_empty() {
        header.push_str(&format!("\nSong title: {}", req_in.title.trim()));
    }
    if !req_in.artist.trim().is_empty() {
        header.push_str(&format!("\nArtist: {}", req_in.artist.trim()));
    }
    let user_prompt = format!("{header}\nInput JSON:\n{input_json}");
    let model = req_in.cfg.model.trim();
    let mode = req_in.mode;

    let payload = match mode {
        LlmApiMode::AnthropicMessages => json!({
            "model": model,
            "max_tokens": 4096,
            "temperature": 0.2,
            "system": SYSTEM_PROMPT,
            "messages": [{ "role": "user", "content": user_prompt }],
        }),
        LlmApiMode::Responses => json!({
            "model": model,
            "instructions": SYSTEM_PROMPT,
            "input": user_prompt,
            "temperature": 0.2,
            "stream": false,
        }),
        LlmApiMode::ChatCompletions | LlmApiMode::Auto => json!({
            "model": model,
            "temperature": 0.2,
            "stream": false,
            "messages": [
                { "role": "system", "content": SYSTEM_PROMPT },
                { "role": "user", "content": user_prompt },
            ],
        }),
    };
    let body = serde_json::to_string(&payload)
        .map_err(|e| format!("Failed to encode LLM request: {e}"))?;

    let mut req = agent
        .post(req_in.url)
        .header("Accept", "application/json")
        .header("Content-Type", "application/json");
    let key = req_in.cfg.api_key.trim();
    if !key.is_empty() {
        if mode == LlmApiMode::AnthropicMessages {
            req = req
                .header("x-api-key", key)
                .header("anthropic-version", "2023-06-01");
        } else {
            req = req.header("Authorization", &format!("Bearer {key}"));
        }
    }

    let mut resp = req
        .send(body)
        .map_err(|e| redact_secret(format!("LLM request failed: {e}"), key))?;
    let status = resp.status().as_u16();
    let content_type = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_owned();
    let resp_text = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| redact_secret(format!("Failed to read LLM response: {e}"), key))?;
    if !(200..300).contains(&status) {
        return Err(sanitize_error_body(status, &resp_text, key));
    }

    let content = match serde_json::from_str::<Value>(&resp_text) {
        Ok(data) => match mode {
            LlmApiMode::AnthropicMessages => extract_anthropic_content(&data),
            LlmApiMode::Responses => extract_responses_content(&data),
            LlmApiMode::ChatCompletions | LlmApiMode::Auto => extract_chat_content(&data),
        }
        .or_else(|| extract_chat_content(&data))
        .or_else(|| extract_responses_content(&data))
        .or_else(|| extract_anthropic_content(&data))
        .ok_or_else(|| "LLM response did not contain translated text.".to_owned())?,
        Err(_) => extract_sse_content(&resp_text)
            .ok_or_else(|| format_non_json_error(status, &content_type, &resp_text, key))?,
    };
    extract_json_translations(&content, req_in.chunk.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_raw_and_fenced_json_translations() {
        let raw = r#"{"translations":["Halo dunia",""]}"#;
        assert_eq!(
            extract_json_translations(raw, 2).unwrap(),
            vec!["Halo dunia".to_owned(), String::new()]
        );
        let fenced = "```json\n{\"translations\":[\"Satu\",\"Dua\"]}\n```";
        assert_eq!(
            extract_json_translations(fenced, 2).unwrap(),
            vec!["Satu".to_owned(), "Dua".to_owned()]
        );
        assert!(extract_json_translations(r#"{"translations":["Only one"]}"#, 2).is_err());
        assert!(extract_json_translations("} {", 1).is_err());
    }

    #[test]
    fn extracts_responses_and_anthropic_payloads() {
        let resp = json!({
            "output": [{ "content": [{ "type": "output_text", "text": "{\"translations\":[\"Hai\"]}" }] }]
        });
        assert_eq!(
            extract_responses_content(&resp).as_deref(),
            Some("{\"translations\":[\"Hai\"]}")
        );
        let anth = json!({
            "content": [{ "type": "text", "text": "{\"translations\":[\"Halo\"]}" }]
        });
        assert_eq!(
            extract_anthropic_content(&anth).as_deref(),
            Some("{\"translations\":[\"Halo\"]}")
        );
    }

    #[test]
    fn parses_sse_and_models_responses() {
        let sse = concat!(
            "data: {\"choices\":[{\"delta\":{\"content\":\"{\\\"translations\\\":[\\\"\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"Halo\\\"]}\"}}]}\n\n",
            "data: [DONE]\n"
        );
        assert_eq!(
            extract_sse_content(sse).as_deref(),
            Some(r#"{"translations":["Halo"]}"#)
        );
        let models = parse_models_response(
            r#"{"data":[{"id":"gpt-4o-mini"},{"id":"claude-sonnet-4-5"},{"id":"gpt-4o-mini"}]}"#,
        )
        .unwrap();
        assert_eq!(models, vec!["claude-sonnet-4-5", "gpt-4o-mini"]);
    }

    #[test]
    fn redacts_api_key_in_error_messages() {
        let msg = sanitize_error_body(
            401,
            r#"{"error":{"message":"Incorrect API key provided: sk-top-secret"}}"#,
            "sk-top-secret",
        );
        assert!(msg.contains("HTTP 401"));
        assert!(!msg.contains("sk-top-secret"));
        assert!(msg.contains("[redacted]"));
    }

    #[test]
    fn system_prompt_forbids_em_dashes_and_ai_slop() {
        let lower = SYSTEM_PROMPT.to_ascii_lowercase();
        assert!(lower.contains("em dash"));
        assert!(lower.contains("do not merge or split"));
        assert!(!SYSTEM_PROMPT.contains('\u{2014}'));
        assert!(!SYSTEM_PROMPT.contains('\u{2013}'));
    }
}
