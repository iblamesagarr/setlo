use crate::platform;
use crate::project::{read_utf8_file, ProjectState};
use keyring_core::Entry;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::Duration;
use tauri::{AppHandle, Manager, State};

const KEYRING_SERVICE: &str = "app.setlo.desktop.ai";
const KEYRING_USER: &str = "api_key";
const DEFAULT_GEMINI_MODEL: &str = "gemini-3.5-flash-lite";
const MAX_LOG_CHARS: usize = 5000;
const FULL_FILE_MAX_LINES: usize = 240;
const WINDOW_RADIUS_LINES: usize = 80;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AiProvider {
    Gemini,
    Openai,
    Ollama,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredAiConfig {
    provider: AiProvider,
    model: String,
    base_url: String,
    auto_fix_on_error: bool,
}

impl Default for StoredAiConfig {
    fn default() -> Self {
        Self {
            provider: AiProvider::Gemini,
            model: DEFAULT_GEMINI_MODEL.to_string(),
            base_url: "https://api.openai.com/v1".to_string(),
            auto_fix_on_error: false,
        }
    }
}

fn normalize_model_for_provider(provider: &AiProvider, model: &str) -> String {
    let trimmed = model.trim();
    if *provider == AiProvider::Gemini && trimmed.eq_ignore_ascii_case("gemini-2.5-flash") {
        // gemini-2.5-flash was deprecated in Dec 2026 in favor of gemini-3.5-flash-lite.
        return DEFAULT_GEMINI_MODEL.to_string();
    }
    if trimmed.is_empty() {
        return match provider {
            AiProvider::Gemini => DEFAULT_GEMINI_MODEL.to_string(),
            AiProvider::Openai => "gpt-4o-mini".to_string(),
            AiProvider::Ollama => "llama3.2".to_string(),
        };
    }
    trimmed.to_string()
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiConfigStatus {
    pub provider: AiProvider,
    pub model: String,
    pub base_url: String,
    pub auto_fix_on_error: bool,
    pub has_api_key: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiFixSuggestion {
    pub target_file: String,
    pub explanation: String,
    pub original_content: String,
    pub fixed_content: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ModelFixPayload {
    explanation: String,
    fixed_content: String,
}

fn config_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|err| format!("Could not locate app data dir: {err}"))?;
    fs::create_dir_all(&dir).map_err(|err| format!("Could not create app data dir: {err}"))?;
    Ok(dir.join("ai_config.json"))
}

fn load_stored_config(app: &AppHandle) -> StoredAiConfig {
    let Ok(path) = config_path(app) else {
        return StoredAiConfig::default();
    };
    let mut cfg = fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<StoredAiConfig>(&raw).ok())
        .unwrap_or_default();
    cfg.model = normalize_model_for_provider(&cfg.provider, &cfg.model);
    cfg
}

fn save_stored_config(app: &AppHandle, cfg: &StoredAiConfig) -> Result<(), String> {
    let path = config_path(app)?;
    let json = serde_json::to_string_pretty(cfg)
        .map_err(|err| format!("Could not serialize AI config: {err}"))?;
    fs::write(path, json).map_err(|err| format!("Could not save AI config: {err}"))
}

fn keyring_entry() -> Result<Entry, String> {
    platform::init_credential_store()?;
    Entry::new(KEYRING_SERVICE, KEYRING_USER)
        .map_err(|err| format!("Could not open Windows Credential Manager: {err}"))
}

fn read_api_key() -> Option<String> {
    if let Ok(env_key) = std::env::var("SETLO_AI_API_KEY") {
        let trimmed = env_key.trim().to_string();
        if !trimmed.is_empty() {
            return Some(trimmed);
        }
    }
    let entry = keyring_entry().ok()?;
    let val = entry.get_password().ok()?;
    let trimmed = val.trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

fn build_status(cfg: &StoredAiConfig) -> AiConfigStatus {
    AiConfigStatus {
        provider: cfg.provider.clone(),
        model: cfg.model.clone(),
        base_url: cfg.base_url.clone(),
        auto_fix_on_error: cfg.auto_fix_on_error,
        has_api_key: read_api_key().is_some(),
    }
}

pub fn extract_error_window(
    source: &str,
    error_line: Option<u32>,
) -> (usize, usize, String) {
    let lines: Vec<&str> = source.lines().collect();
    if lines.len() <= FULL_FILE_MAX_LINES {
        return (0, lines.len(), source.to_string());
    }
    let center = error_line
        .map(|l| l.saturating_sub(1) as usize)
        .unwrap_or(0)
        .min(lines.len().saturating_sub(1));
    let start = center.saturating_sub(WINDOW_RADIUS_LINES);
    let end = (center + WINDOW_RADIUS_LINES + 1).min(lines.len());
    let snippet = lines[start..end].join("\n");
    (start, end, snippet)
}

pub fn splice_snippet_back(
    original: &str,
    start_line: usize,
    end_line: usize,
    fixed_snippet: &str,
) -> String {
    let lines: Vec<&str> = original.lines().collect();
    if start_line == 0 && end_line >= lines.len() {
        return fixed_snippet.to_string();
    }
    let eol = if original.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out: Vec<&str> = Vec::new();
    out.extend_from_slice(&lines[..start_line.min(lines.len())]);
    for l in fixed_snippet.lines() {
        out.push(l);
    }
    if end_line < lines.len() {
        out.extend_from_slice(&lines[end_line..]);
    }
    let mut joined = out.join(eol);
    if original.ends_with('\n') {
        joined.push_str(eol);
    }
    joined
}

fn is_error_marker_line(line: &str) -> bool {
    let t = line.trim();
    t.starts_with('!')
        || t.starts_with("error:")
        || t.contains("Undefined control sequence")
        || t.contains("LaTeX Error:")
        || t.contains("Emergency stop")
        || t.contains("Runaway argument")
        || t.contains("Missing ")
        || t.contains("File `")
        || t.contains("Environment ")
        || t.contains("Fatal error")
}

/// Extracts high-signal LaTeX error blocks from long compiler logs so the actual
/// error isn't dropped when verbose package loading pushes it far above the tail.
pub fn extract_relevant_error_log(log: &str, max_chars: usize) -> String {
    if log.chars().count() <= max_chars {
        return log.to_string();
    }
    let lines: Vec<&str> = log.lines().collect();
    let mut keep = vec![false; lines.len()];
    let mut matched_any = false;

    for (idx, line) in lines.iter().enumerate() {
        if is_error_marker_line(line) {
            matched_any = true;
            let start = idx.saturating_sub(1);
            let end = (idx + 6).min(lines.len());
            for k in &mut keep[start..end] {
                *k = true;
            }
        }
    }

    if !matched_any {
        let chars: Vec<char> = log.chars().collect();
        let start = chars.len().saturating_sub(max_chars);
        return chars[start..].iter().collect();
    }

    let mut sections = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        if keep[i] {
            let start = i;
            while i < lines.len() && keep[i] {
                i += 1;
            }
            sections.push(lines[start..i].join("\n"));
        } else {
            i += 1;
        }
    }

    let mut focused = sections.join("\n...\n");
    let tail_budget = 700usize.min(max_chars / 4);
    let log_chars: Vec<char> = log.chars().collect();
    let tail: String = log_chars[log_chars.len().saturating_sub(tail_budget)..]
        .iter()
        .collect();
    if !focused.contains(tail.trim()) && focused.chars().count() + tail.chars().count() < max_chars
    {
        focused.push_str("\n---\n");
        focused.push_str(&tail);
    }

    if focused.chars().count() > max_chars {
        focused.chars().take(max_chars).collect()
    } else {
        focused
    }
}

pub fn validate_fixed_snippet(original_snippet: &str, fixed_snippet: &str) -> Result<(), String> {
    if fixed_snippet.trim().is_empty() {
        return Err("AI returned an empty fixed snippet.".to_string());
    }
    let orig_lines = original_snippet.lines().count();
    let fixed_lines = fixed_snippet.lines().count();
    if orig_lines >= 10 && fixed_lines * 5 < orig_lines * 2 {
        return Err(format!(
            "AI returned only {fixed_lines} lines instead of the full {orig_lines}-line snippet. Rejected to protect your file."
        ));
    }
    Ok(())
}

pub fn extract_http_error_message(status: u16, body: &str) -> String {
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(body) {
        if let Some(msg) = val.pointer("/error/message").and_then(|v| v.as_str()) {
            return format!("HTTP {status}: {}", msg.trim());
        }
        if let Some(msg) = val.get("error").and_then(|v| v.as_str()) {
            return format!("HTTP {status}: {}", msg.trim());
        }
        if let Some(msg) = val.get("message").and_then(|v| v.as_str()) {
            return format!("HTTP {status}: {}", msg.trim());
        }
    }
    let snippet: String = body.trim().chars().take(240).collect();
    if snippet.is_empty() {
        format!("HTTP {status}")
    } else {
        format!("HTTP {status}: {snippet}")
    }
}

pub fn extract_gemini_text(val: &serde_json::Value) -> Result<String, String> {
    if let Some(block) = val
        .pointer("/promptFeedback/blockReason")
        .and_then(|v| v.as_str())
    {
        return Err(format!("Gemini blocked this request ({block})."));
    }
    let parts = val
        .pointer("/candidates/0/content/parts")
        .and_then(|v| v.as_array());
    if let Some(arr) = parts {
        // Skip internal reasoning parts (`"thought": true`) emitted by Gemini 2.5+/3.x models.
        let mut collected = String::new();
        for part in arr {
            if part
                .get("thought")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
            {
                continue;
            }
            if let Some(t) = part.get("text").and_then(|v| v.as_str()) {
                collected.push_str(t);
            }
        }
        if !collected.trim().is_empty() {
            return Ok(collected);
        }
    }
    if let Some(reason) = val
        .pointer("/candidates/0/finishReason")
        .and_then(|v| v.as_str())
    {
        return Err(format!(
            "Gemini returned no text output (finishReason: {reason})."
        ));
    }
    Err("Gemini response did not include text output.".to_string())
}

fn resolve_target_file(
    root: &std::path::Path,
    primary: &str,
    fallback: Option<&str>,
) -> Result<crate::project::FileContent, String> {
    if let Ok(loaded) = read_utf8_file(root, primary) {
        return Ok(loaded);
    }
    if let Some(fb) = fallback {
        if fb != primary {
            return read_utf8_file(root, fb);
        }
    }
    read_utf8_file(root, primary)
}

pub fn parse_ai_fix_response(raw: &str) -> Result<(String, String), String> {
    let trimmed = raw.trim();
    let stripped = if let Some(after_fence) = trimmed.strip_prefix("```json") {
        after_fence
            .trim()
            .strip_suffix("```")
            .unwrap_or(after_fence)
            .trim()
    } else if let Some(after_fence) = trimmed.strip_prefix("```") {
        after_fence
            .trim()
            .strip_suffix("```")
            .unwrap_or(after_fence)
            .trim()
    } else {
        trimmed
    };

    // Extract outermost JSON object if model added prose around it.
    let json_slice = if let (Some(first), Some(last)) = (stripped.find('{'), stripped.rfind('}')) {
        &stripped[first..=last]
    } else {
        stripped
    };

    let parsed: ModelFixPayload = serde_json::from_str(json_slice)
        .map_err(|err| format!("AI returned an unreadable response format: {err}"))?;
    let fixed = parsed.fixed_content;
    if fixed.trim().is_empty() {
        return Err("AI returned an empty fixed snippet.".to_string());
    }
    Ok((parsed.explanation.trim().to_string(), fixed))
}

fn build_http_agent() -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(60)))
        .http_status_as_error(false)
        .build();
    ureq::Agent::new_with_config(config)
}

fn call_gemini(api_key: &str, model: &str, prompt: &str, structured: bool) -> Result<String, String> {
    let clean_model = model.trim();
    if clean_model.is_empty() {
        return Err("Gemini model name cannot be empty.".to_string());
    }
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{clean_model}:generateContent"
    );
    let mut gen_cfg = serde_json::json!({
        "maxOutputTokens": 8192
    });
    if structured {
        gen_cfg["responseMimeType"] = serde_json::json!("application/json");
        gen_cfg["responseSchema"] = serde_json::json!({
            "type": "OBJECT",
            "properties": {
                "explanation": { "type": "STRING" },
                "fixedContent": { "type": "STRING" }
            },
            "required": ["explanation", "fixedContent"]
        });
    }
    let body = serde_json::json!({
        "contents": [{ "role": "user", "parts": [{ "text": prompt }] }],
        "generationConfig": gen_cfg
    });
    let payload = serde_json::to_string(&body)
        .map_err(|err| format!("Could not serialize Gemini request: {err}"))?;
    let agent = build_http_agent();
    let mut resp = agent
        .post(&url)
        .header("x-goog-api-key", api_key)
        .header("Content-Type", "application/json")
        .send(payload.as_bytes())
        .map_err(|err| format!("Gemini network error: {err}"))?;
    let status = resp.status().as_u16();
    let text = resp
        .body_mut()
        .read_to_string()
        .map_err(|err| format!("Could not read Gemini response: {err}"))?;
    if status >= 400 {
        return Err(format!(
            "Gemini API error ({})",
            extract_http_error_message(status, &text)
        ));
    }
    let val: serde_json::Value = serde_json::from_str(&text)
        .map_err(|err| format!("Could not parse Gemini response: {err}"))?;
    extract_gemini_text(&val)
}

fn call_openai_compatible(
    api_key: Option<&str>,
    base_url: &str,
    model: &str,
    prompt: &str,
    structured: bool,
) -> Result<String, String> {
    let trimmed_base = base_url.trim().trim_end_matches('/');
    if trimmed_base.is_empty() {
        return Err("API base URL cannot be empty.".to_string());
    }
    let url = format!("{trimmed_base}/chat/completions");
    let sys_msg = if structured {
        "You fix LaTeX compile errors. Respond ONLY with valid JSON: {\"explanation\": \"...\", \"fixedContent\": \"...\"}."
    } else {
        "Reply briefly with OK."
    };
    let mut body = serde_json::json!({
        "model": model.trim(),
        "messages": [
            { "role": "system", "content": sys_msg },
            { "role": "user", "content": prompt }
        ]
    });
    if structured {
        body["temperature"] = serde_json::json!(0.1);
    }
    let payload = serde_json::to_string(&body)
        .map_err(|err| format!("Could not serialize AI request: {err}"))?;
    let agent = build_http_agent();
    let mut req = agent.post(&url).header("Content-Type", "application/json");
    if let Some(key) = api_key {
        if !key.trim().is_empty() {
            req = req.header("Authorization", &format!("Bearer {}", key.trim()));
        }
    }
    let mut resp = req
        .send(payload.as_bytes())
        .map_err(|err| format!("AI network error: {err}"))?;
    let status = resp.status().as_u16();
    let text = resp
        .body_mut()
        .read_to_string()
        .map_err(|err| format!("Could not read AI response: {err}"))?;
    if status >= 400 {
        return Err(format!(
            "AI API error ({})",
            extract_http_error_message(status, &text)
        ));
    }
    let val: serde_json::Value = serde_json::from_str(&text)
        .map_err(|err| format!("Could not parse AI response: {err}"))?;
    val.pointer("/choices/0/message/content")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .ok_or_else(|| "AI response did not include message content.".to_string())
}

#[tauri::command]
pub async fn ai_test_connection(
    provider: Option<AiProvider>,
    model: Option<String>,
    base_url: Option<String>,
    api_key: Option<String>,
    app: AppHandle,
) -> Result<String, String> {
    let saved = load_stored_config(&app);
    let chosen_provider = provider.unwrap_or(saved.provider);
    let chosen_model =
        normalize_model_for_provider(&chosen_provider, model.as_deref().unwrap_or(&saved.model));
    let chosen_base = base_url.unwrap_or(saved.base_url);
    let key = api_key
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(read_api_key);

    if chosen_provider != AiProvider::Ollama && key.is_none() {
        return Err("No API key found. Paste your API key first (or switch to Local Ollama).".to_string());
    }

    let model_for_msg = chosen_model.clone();
    tauri::async_runtime::spawn_blocking(move || match chosen_provider {
        AiProvider::Gemini => call_gemini(key.as_deref().unwrap_or(""), &chosen_model, "Reply OK.", false),
        AiProvider::Openai => {
            call_openai_compatible(key.as_deref(), &chosen_base, &chosen_model, "Reply OK.", false)
        }
        AiProvider::Ollama => {
            let url = if chosen_base.trim().is_empty() || chosen_base.contains("api.openai.com") {
                "http://localhost:11434/v1"
            } else {
                chosen_base.as_str()
            };
            call_openai_compatible(None, url, &chosen_model, "Reply OK.", false)
        }
    })
    .await
    .map_err(|err| format!("AI connection check panicked: {err}"))??;

    Ok(format!("Connected to {model_for_msg}."))
}

#[tauri::command]
pub fn ai_get_config(app: AppHandle) -> AiConfigStatus {
    let cfg = load_stored_config(&app);
    build_status(&cfg)
}

#[tauri::command]
pub fn ai_save_config(
    provider: AiProvider,
    model: String,
    base_url: String,
    auto_fix_on_error: bool,
    api_key: Option<String>,
    app: AppHandle,
) -> Result<AiConfigStatus, String> {
    let clean_model = normalize_model_for_provider(&provider, &model);
    let cfg = StoredAiConfig {
        provider,
        model: clean_model,
        base_url: base_url.trim().to_string(),
        auto_fix_on_error,
    };
    save_stored_config(&app, &cfg)?;

    if let Some(raw_key) = api_key {
        let trimmed = raw_key.trim();
        if !trimmed.is_empty() {
            let entry = keyring_entry()?;
            entry
                .set_password(trimmed)
                .map_err(|err| format!("Could not save API key securely: {err}"))?;
        }
    }
    Ok(build_status(&cfg))
}

#[tauri::command]
pub fn ai_clear_api_key(app: AppHandle) -> Result<AiConfigStatus, String> {
    if let Ok(entry) = keyring_entry() {
        let _ = entry.delete_credential();
    }
    let cfg = load_stored_config(&app);
    Ok(build_status(&cfg))
}

#[tauri::command]
pub async fn ai_suggest_fix(
    target_file: String,
    fallback_file: Option<String>,
    error_log: String,
    error_line: Option<u32>,
    app: AppHandle,
    project_state: State<'_, ProjectState>,
) -> Result<AiFixSuggestion, String> {
    if error_log.trim().is_empty() {
        return Err("No compile error log provided. AI Fix only runs on failed builds.".to_string());
    }
    let cfg = load_stored_config(&app);
    let api_key = read_api_key();

    if cfg.provider != AiProvider::Ollama && api_key.is_none() {
        return Err("No AI API key saved. Open Preferences -> AI Error Auto-Fix, paste your API key, and click Save AI settings (or pick Local Ollama).".to_string());
    }

    let root = project_state
        .0
        .lock()
        .map_err(|_| "Project state lock failed.".to_string())?
        .clone()
        .ok_or_else(|| "No project folder is open.".to_string())?;

    let loaded = resolve_target_file(&root, &target_file, fallback_file.as_deref())?;
    let original_content = loaded.content;
    let (start_line, end_line, snippet) = extract_error_window(&original_content, error_line);
    let trimmed_log = extract_relevant_error_log(&error_log, MAX_LOG_CHARS);

    let prompt = format!(
        "You are a senior LaTeX engineer fixing a Tectonic (XeTeX) compile error in `{}`.\n\
Make the MINIMUM edit required to fix the compile error while preserving the author's wording and formatting.\n\
Rules:\n\
- Do NOT suggest shell escape commands or delete content.\n\
- If a package is missing (e.g. multirow, booktabs, graphicx, xcolor, tabularx), add the needed \\usepackage line in the preamble.\n\
- For \\multirow, always pass 3 arguments: \\multirow{{rows}}{{width}}{{content}}.\n\
- Return the COMPLETE replacement for the entire LaTeX snippet below (every line shown, not just the edited line).\n\
- Return STRICT JSON ONLY with keys \"explanation\" (1 short sentence) and \"fixedContent\" (no markdown fences).\n\n\
Compiler error log:\n{}\n\n\
LaTeX snippet (lines {}-{}):\n{}",
        loaded.path,
        trimmed_log,
        start_line + 1,
        end_line,
        snippet,
    );

    let provider = cfg.provider.clone();
    let model = cfg.model.clone();
    let base_url = cfg.base_url.clone();

    let raw_reply = tauri::async_runtime::spawn_blocking(move || match provider {
        AiProvider::Gemini => call_gemini(api_key.as_deref().unwrap_or(""), &model, &prompt, true),
        AiProvider::Openai => {
            call_openai_compatible(api_key.as_deref(), &base_url, &model, &prompt, true)
        }
        AiProvider::Ollama => {
            let url = if base_url.trim().is_empty() || base_url.contains("api.openai.com") {
                "http://localhost:11434/v1"
            } else {
                base_url.as_str()
            };
            call_openai_compatible(None, url, &model, &prompt, true)
        }
    })
    .await
    .map_err(|err| format!("AI task panicked: {err}"))??;

    let (explanation, fixed_snippet) = parse_ai_fix_response(&raw_reply)?;
    validate_fixed_snippet(&snippet, &fixed_snippet)?;
    let fixed_content = splice_snippet_back(&original_content, start_line, end_line, &fixed_snippet);

    if fixed_content == original_content {
        return Err("AI did not propose any changes to fix the error.".to_string());
    }

    Ok(AiFixSuggestion {
        target_file: loaded.path,
        explanation,
        original_content,
        fixed_content,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_and_fenced_json_ai_responses() {
        let fenced = "```json\n{\"explanation\":\"Added missing package\",\"fixedContent\":\"\\\\usepackage{multirow}\"}\n```";
        let (exp, fixed) = parse_ai_fix_response(fenced).expect("parse fenced");
        assert_eq!(exp, "Added missing package");
        assert_eq!(fixed, "\\usepackage{multirow}");

        assert!(parse_ai_fix_response("{\"explanation\":\"x\",\"fixedContent\":\"  \"}").is_err());
    }

    #[test]
    fn extracts_window_and_splices_snippet_cleanly() {
        let src = (1..=300)
            .map(|i| format!("line {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let (start, end, snippet) = extract_error_window(&src, Some(150));
        assert!(snippet.contains("line 150"));
        assert!(end - start < 200);

        let patched = snippet.replace("line 150", "line 150 FIXED");
        let spliced = splice_snippet_back(&src, start, end, &patched);
        assert!(spliced.contains("line 1\n"));
        assert!(spliced.contains("line 150 FIXED"));
        assert!(spliced.contains("line 300"));
    }

    #[test]
    fn preserves_middle_error_block_when_extracting_long_logs() {
        let mut log = String::new();
        for i in 0..120 {
            log.push_str(&format!("Package info line {i} loading harmless font metric data.\n"));
        }
        log.push_str("! Undefined control sequence.\n");
        log.push_str("l.115 \\multirow{bad}\n");
        for i in 120..260 {
            log.push_str(&format!("Trailing stats line {i} with memory usage numbers.\n"));
        }
        assert!(log.len() > 5000);
        let focused = extract_relevant_error_log(&log, 2000);
        assert!(focused.contains("! Undefined control sequence."));
        assert!(focused.contains("l.115 \\multirow{bad}"));
    }

    #[test]
    fn extracts_non_thought_gemini_part_and_http_error_message() {
        let reply = serde_json::json!({
            "candidates": [{
                "content": {
                    "parts": [
                        { "text": "Let me think about the missing package...", "thought": true },
                        { "text": "{\"explanation\":\"Added multirow\",\"fixedContent\":\"ok\"}" }
                    ]
                }
            }]
        });
        let text = extract_gemini_text(&reply).expect("non-thought text");
        assert!(text.starts_with('{'));
        assert!(!text.contains("Let me think"));

        let err_body = r#"{"error":{"code":400,"message":"API key not valid. Please pass a valid API key."}}"#;
        assert_eq!(
            extract_http_error_message(400, err_body),
            "HTTP 400: API key not valid. Please pass a valid API key."
        );
    }

    #[test]
    fn rejects_truncated_snippet_and_upgrades_deprecated_gemini_model() {
        let original = (1..=30).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n");
        assert!(validate_fixed_snippet(&original, "line 1 fixed").is_err());
        assert!(validate_fixed_snippet(&original, &original).is_ok());

        assert_eq!(
            normalize_model_for_provider(&AiProvider::Gemini, "gemini-2.5-flash"),
            "gemini-3.5-flash-lite"
        );
        assert_eq!(
            normalize_model_for_provider(&AiProvider::Gemini, "gemini-3.7-flash"),
            "gemini-3.7-flash"
        );
    }

    #[cfg(windows)]
    #[test]
    fn windows_credential_store_round_trips_probe_secret() {
        platform::init_credential_store().expect("init store");
        let entry = Entry::new("app.setlo.desktop.ai_probe", "probe_user").expect("entry");
        entry.set_password("setlo-probe-value").expect("set_password");
        let loaded = entry.get_password().expect("get_password");
        let _ = entry.delete_credential();
        assert_eq!(loaded, "setlo-probe-value");
    }
}
