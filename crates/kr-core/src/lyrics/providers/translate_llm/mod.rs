mod wire;

use std::sync::OnceLock;
use std::time::Duration;

use sha1::{Digest, Sha1};

use crate::config::{LlmApiMode, TranslationSettings};
use crate::lyrics::model::Line;

use self::wire::{LlmChunkRequest, parse_models_response, redact_secret, request_llm_chunk};
use super::translate::{apply_translations, collect_translatable_lines};

const MAX_LLM_CHUNK_LINES: usize = 80;
const MAX_LLM_CHUNK_CHARS: usize = 5500;
const LLM_TIMEOUT_SECS: u64 = 90;
const LLM_TEST_TIMEOUT_SECS: u64 = 45;
const MODELS_TIMEOUT_SECS: u64 = 12;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LlmTranslateConfig {
    pub endpoint: String,
    pub mode: LlmApiMode,
    pub api_key: String,
    pub model: String,
}

impl LlmTranslateConfig {
    pub fn from_settings(settings: &TranslationSettings, api_key: String) -> Self {
        Self {
            endpoint: settings.llm_endpoint.trim().to_owned(),
            mode: settings.llm_mode,
            api_key: api_key.trim().to_owned(),
            model: settings.llm_model.trim().to_owned(),
        }
    }
}

fn strip_http_scheme_ci(raw: &str) -> Option<&str> {
    raw.get(..7)
        .filter(|s| s.eq_ignore_ascii_case("http://"))
        .and_then(|_| raw.get(7..))
}

fn has_http_or_https_ci(raw: &str) -> bool {
    strip_http_scheme_ci(raw).is_some()
        || raw
            .get(..8)
            .is_some_and(|s| s.eq_ignore_ascii_case("https://"))
}

pub fn is_loopback_endpoint(raw: &str) -> bool {
    let trimmed = raw.trim();
    let Some(rest) = strip_http_scheme_ci(trimmed) else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority.rsplit('@').next().unwrap_or(authority);
    let host = if let Some(after_bracket) = host_port.strip_prefix('[') {
        after_bracket.split(']').next().unwrap_or("")
    } else {
        host_port.split(':').next().unwrap_or("")
    };
    host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1" || host == "::1"
}

pub fn is_insecure_remote_http(raw: &str) -> bool {
    let trimmed = raw.trim();
    strip_http_scheme_ci(trimmed).is_some() && !is_loopback_endpoint(trimmed)
}

// Strip pasted request suffixes so callers always work with the `/v1` base URL.
pub fn normalize_llm_endpoint(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err("Endpoint URL is empty.".to_owned());
    }
    if trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("Endpoint URL cannot contain spaces.".to_owned());
    }
    if !has_http_or_https_ci(trimmed) {
        return Err("Endpoint URL must start with https:// or http://.".to_owned());
    }
    let base = trimmed
        .strip_suffix("/chat/completions")
        .or_else(|| trimmed.strip_suffix("/responses"))
        .or_else(|| trimmed.strip_suffix("/messages"))
        .or_else(|| trimmed.strip_suffix("/models"))
        .unwrap_or(trimmed)
        .trim_end_matches('/');
    Ok(base.to_owned())
}

pub fn resolve_api_mode(raw_endpoint: &str, mode: LlmApiMode) -> LlmApiMode {
    if mode != LlmApiMode::Auto {
        return mode;
    }
    let lower = raw_endpoint
        .trim()
        .trim_end_matches('/')
        .to_ascii_lowercase();
    if lower.contains("anthropic.com") || lower.ends_with("/messages") {
        LlmApiMode::AnthropicMessages
    } else if lower.ends_with("/responses") {
        LlmApiMode::Responses
    } else {
        LlmApiMode::ChatCompletions
    }
}

pub fn request_url_for_mode(base_url: &str, mode: LlmApiMode) -> String {
    let base = base_url.trim_end_matches('/');
    match mode {
        LlmApiMode::AnthropicMessages => format!("{base}/messages"),
        LlmApiMode::Responses => format!("{base}/responses"),
        LlmApiMode::ChatCompletions | LlmApiMode::Auto => format!("{base}/chat/completions"),
    }
}

pub fn llm_ready(cfg: &LlmTranslateConfig) -> Result<(String, LlmApiMode), String> {
    let base = normalize_llm_endpoint(&cfg.endpoint)?;
    let mode = resolve_api_mode(&cfg.endpoint, cfg.mode);
    if cfg.model.trim().is_empty() {
        return Err("Model name is required.".to_owned());
    }
    if cfg.api_key.trim().is_empty() && !is_loopback_endpoint(&base) {
        return Err("API key is required for remote endpoints.".to_owned());
    }
    Ok((base, mode))
}

// Embed short hash of endpoint, mode, and model so switching refreshes cache without storing secrets.
pub fn llm_cache_tag(target: &str, cfg: &LlmTranslateConfig) -> String {
    let base = normalize_llm_endpoint(&cfg.endpoint).unwrap_or_else(|_| cfg.endpoint.clone());
    let mode = resolve_api_mode(&cfg.endpoint, cfg.mode);
    let key = format!(
        "{}|{}|{}",
        base,
        mode.as_str(),
        cfg.model.trim().to_ascii_lowercase()
    );
    let digest = Sha1::digest(key.as_bytes());
    let mut short = String::with_capacity(8);
    for byte in &digest[..4] {
        short.push_str(&format!("{byte:02x}"));
    }
    format!("{target}|llm:{short}")
}

fn target_language_name(code: &str) -> &str {
    match code {
        "id" => "Indonesian",
        "en" => "English",
        "fr" => "French",
        "es" => "Spanish",
        "zh-CN" | "zh" => "Simplified Chinese",
        "ru" => "Russian",
        "ja" => "Japanese",
        "ko" => "Korean",
        other => other,
    }
}

fn chunk_for_llm(texts: &[String]) -> Vec<&[String]> {
    let mut chunks = Vec::new();
    let mut start = 0;
    let mut chars = 0;
    for (idx, text) in texts.iter().enumerate() {
        let len = text.chars().count() + 8;
        if idx > start && (idx - start >= MAX_LLM_CHUNK_LINES || chars + len > MAX_LLM_CHUNK_CHARS)
        {
            chunks.push(&texts[start..idx]);
            start = idx;
            chars = 0;
        }
        chars += len;
    }
    if start < texts.len() {
        chunks.push(&texts[start..]);
    }
    chunks
}

fn build_agent(timeout_secs: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(timeout_secs)))
        .http_status_as_error(false)
        .build()
        .into()
}

fn shared_llm_agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| build_agent(LLM_TIMEOUT_SECS))
}

pub(super) fn translate_lines_llm(
    lines: &mut [Line],
    target: &str,
    title: &str,
    artist: &str,
    cfg: &LlmTranslateConfig,
) -> Result<(), String> {
    let (base, mode) = llm_ready(cfg)?;
    let url = request_url_for_mode(&base, mode);
    let (indices, texts) = collect_translatable_lines(lines);
    if texts.is_empty() {
        return Err("No lyric lines to translate.".to_owned());
    }
    let target_name = target_language_name(target);
    let agent = shared_llm_agent();
    let mut translated_all = Vec::with_capacity(texts.len());

    for chunk in chunk_for_llm(&texts) {
        let translated = request_llm_chunk(
            agent,
            &LlmChunkRequest {
                url: &url,
                mode,
                cfg,
                target_lang: target_name,
                title,
                artist,
                chunk,
            },
        )?;
        translated_all.extend(translated);
    }

    if translated_all.len() != indices.len() {
        return Err("LLM translation count mismatch.".to_owned());
    }
    apply_translations(lines, &indices, translated_all);
    Ok(())
}

pub fn test_llm_connection(cfg: &LlmTranslateConfig, target: &str) -> Result<String, String> {
    let (base, mode) = llm_ready(cfg)?;
    let url = request_url_for_mode(&base, mode);
    let sample = if target == "en" {
        vec!["君の声が聞こえる".to_owned()]
    } else {
        vec!["Even in the darkest night, I hear you".to_owned()]
    };
    let agent = build_agent(LLM_TEST_TIMEOUT_SECS);
    let out = request_llm_chunk(
        &agent,
        &LlmChunkRequest {
            url: &url,
            mode,
            cfg,
            target_lang: target_language_name(target),
            title: "Connection Test",
            artist: "",
            chunk: &sample,
        },
    )?;
    Ok(out.into_iter().next().unwrap_or_default())
}

pub fn fetch_llm_models(cfg: &LlmTranslateConfig) -> Result<Vec<String>, String> {
    let base = normalize_llm_endpoint(&cfg.endpoint)?;
    let mode = resolve_api_mode(&cfg.endpoint, cfg.mode);
    let url = format!("{}/models", base.trim_end_matches('/'));
    let agent = build_agent(MODELS_TIMEOUT_SECS);
    let mut req = agent.get(&url).header("Accept", "application/json");
    let key = cfg.api_key.trim();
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
        .call()
        .map_err(|e| redact_secret(format!("Failed to fetch models: {e}"), key))?;
    let status = resp.status().as_u16();
    let body = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| redact_secret(format!("Failed to read models response: {e}"), key))?;
    if !(200..300).contains(&status) {
        return Err(wire::sanitize_error_body(status, &body, key));
    }
    parse_models_response(&body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_base_urls_and_allows_http_with_warning() {
        assert_eq!(
            normalize_llm_endpoint("https://api.openai.com/v1/chat/completions").unwrap(),
            "https://api.openai.com/v1"
        );
        assert_eq!(
            normalize_llm_endpoint("https://api.anthropic.com/v1/messages").unwrap(),
            "https://api.anthropic.com/v1"
        );
        assert_eq!(
            normalize_llm_endpoint("http://38.102.126.42:10161/v1/").unwrap(),
            "http://38.102.126.42:10161/v1"
        );
        assert!(is_insecure_remote_http("http://38.102.126.42:10161/v1"));
        assert!(is_insecure_remote_http("HTTP://localhost:80@evil.com/v1"));
        assert!(!is_loopback_endpoint("http://localhost:80@evil.com/v1"));
        assert!(is_loopback_endpoint("HTTP://LOCALHOST:11434/v1"));
        assert!(!is_insecure_remote_http("http://localhost:11434/v1"));
        assert!(!is_insecure_remote_http("https://api.openai.com/v1"));
        assert!(normalize_llm_endpoint("HTTPS://api.openai.com/v1").is_ok());
        assert!(normalize_llm_endpoint("ftp://example.com/v1").is_err());
        assert!(normalize_llm_endpoint("").is_err());
    }

    #[test]
    fn resolves_api_modes_and_urls() {
        assert_eq!(
            resolve_api_mode("https://api.anthropic.com/v1", LlmApiMode::Auto),
            LlmApiMode::AnthropicMessages
        );
        assert_eq!(
            resolve_api_mode("https://example.com/v1/responses", LlmApiMode::Auto),
            LlmApiMode::Responses
        );
        assert_eq!(
            resolve_api_mode("https://api.openai.com/v1", LlmApiMode::Auto),
            LlmApiMode::ChatCompletions
        );
        assert_eq!(
            request_url_for_mode("https://api.openai.com/v1", LlmApiMode::Responses),
            "https://api.openai.com/v1/responses"
        );
        assert_eq!(
            request_url_for_mode(
                "https://api.anthropic.com/v1",
                LlmApiMode::AnthropicMessages
            ),
            "https://api.anthropic.com/v1/messages"
        );
    }

    #[test]
    fn cache_tag_changes_with_model_and_mode_without_key() {
        let mut a = LlmTranslateConfig {
            endpoint: "https://api.openai.com/v1".to_owned(),
            mode: LlmApiMode::ChatCompletions,
            api_key: "sk-secret-value".to_owned(),
            model: "gpt-4o-mini".to_owned(),
        };
        let tag_a = llm_cache_tag("id", &a);
        assert!(!tag_a.contains("sk-secret"));

        a.mode = LlmApiMode::Responses;
        let tag_b = llm_cache_tag("id", &a);
        assert_ne!(tag_a, tag_b);

        a.model = "gpt-4.1-mini".to_owned();
        let tag_c = llm_cache_tag("id", &a);
        assert_ne!(tag_b, tag_c);
    }
}
