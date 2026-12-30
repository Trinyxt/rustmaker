//! Lightweight AI assistant client supporting:
//! - Anthropic Claude Messages API (`https://api.anthropic.com/v1/messages`)
//! - Nexorin / OpenAI-compatible API (`https://ai.nexorin.xyz/v1/chat/completions`)
//!
//! API keys are read from environment variables or `%APPDATA%\rustmaker\ai.conf`
//! and passed via curl config stdin so they never appear in process arguments.

use std::fs;
use std::io::Write;
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

static REQ_COUNTER: AtomicU64 = AtomicU64::new(1);

pub const CLAUDE_ENDPOINT: &str = "https://api.anthropic.com/v1/messages";
pub const CLAUDE_MODELS_ENDPOINT: &str = "https://api.anthropic.com/v1/models";
pub const CLAUDE_DEFAULT_MODEL: &str = "claude-sonnet-5-6";
pub const NEXORIN_DEFAULT_BASE: &str = "https://ai.nexorin.xyz/v1";
pub const NEXORIN_DEFAULT_MODEL: &str = "deepseek-v4.1-flash";

pub const CLAUDE_FALLBACK_MODELS: &[&str] = &[
    "claude-sonnet-5-6",
    "claude-opus-5-6",
    "claude-fable-5-2",
    "claude-haiku-5-5",
];
pub const NEXORIN_FALLBACK_MODELS: &[&str] = &[
    "deepseek-v4.1-flash",
    "gpt-5.4",
    "gpt-5.4-mini",
    "claude-sonnet-5-6",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiProvider {
    Claude,
    Nexorin,
}

impl AiProvider {
    pub fn label(self) -> &'static str {
        match self {
            AiProvider::Claude => "Claude API",
            AiProvider::Nexorin => "Nexorin Factory",
        }
    }
}

#[derive(Debug, Clone)]
pub struct AiConfig {
    pub provider: AiProvider,
    pub claude_api_key: String,
    pub claude_model: String,
    pub nexorin_api_key: String,
    pub nexorin_base_url: String,
    pub nexorin_model: String,
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            provider: AiProvider::Nexorin,
            claude_api_key: String::new(),
            claude_model: CLAUDE_DEFAULT_MODEL.to_string(),
            nexorin_api_key: String::new(),
            nexorin_base_url: NEXORIN_DEFAULT_BASE.to_string(),
            nexorin_model: NEXORIN_DEFAULT_MODEL.to_string(),
        }
    }
}

impl AiConfig {
    pub fn active_key_present(&self) -> bool {
        match self.provider {
            AiProvider::Claude => !self.claude_api_key.trim().is_empty(),
            AiProvider::Nexorin => !self.nexorin_api_key.trim().is_empty(),
        }
    }

    pub fn active_model(&self) -> &str {
        match self.provider {
            AiProvider::Claude => &self.claude_model,
            AiProvider::Nexorin => &self.nexorin_model,
        }
    }

    pub fn set_active_model(&mut self, model: String) {
        match self.provider {
            AiProvider::Claude => self.claude_model = model,
            AiProvider::Nexorin => self.nexorin_model = model,
        }
    }

    pub fn fallback_models(&self) -> Vec<String> {
        let list = match self.provider {
            AiProvider::Claude => CLAUDE_FALLBACK_MODELS,
            AiProvider::Nexorin => NEXORIN_FALLBACK_MODELS,
        };
        list.iter().map(|s| s.to_string()).collect()
    }
}

pub fn config_path() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("rustmaker")
        .join("ai.conf")
}

/// Loads AI config from `%APPDATA%\rustmaker\ai.conf`, falling back to env vars.
pub fn load_config() -> AiConfig {
    let mut cfg = AiConfig::default();

    if let Ok(text) = fs::read_to_string(config_path()) {
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                let val = v.trim();
                match k.trim() {
                    "provider" => {
                        cfg.provider = if val.eq_ignore_ascii_case("nexorin") {
                            AiProvider::Nexorin
                        } else {
                            AiProvider::Claude
                        };
                    }
                    "claude_api_key" => cfg.claude_api_key = val.to_string(),
                    "claude_model" if !val.is_empty() => cfg.claude_model = val.to_string(),
                    "nexorin_api_key" => cfg.nexorin_api_key = val.to_string(),
                    "nexorin_base_url" if !val.is_empty() => cfg.nexorin_base_url = val.to_string(),
                    "nexorin_model" if !val.is_empty() => cfg.nexorin_model = val.to_string(),
                    _ => {}
                }
            }
        }
    }

    if cfg.claude_api_key.is_empty()
        && let Ok(env_key) = std::env::var("ANTHROPIC_API_KEY")
    {
        cfg.claude_api_key = env_key.trim().to_string();
    }
    if cfg.nexorin_api_key.is_empty()
        && let Ok(env_key) = std::env::var("NEXORIN_API_KEY")
    {
        cfg.nexorin_api_key = env_key.trim().to_string();
    }

    cfg
}

/// Writes a starter template `%APPDATA%\rustmaker\ai.conf` if it does not already exist.
pub fn ensure_config_template() -> Result<PathBuf, String> {
    let path = config_path();
    if path.exists() {
        return Ok(path);
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let template = format!(
        "# rustmaker AI assistant configuration\n\
         # provider = claude | nexorin\n\
         provider=nexorin\n\
         \n\
         # Anthropic Claude API\n\
         claude_api_key=\n\
         claude_model={CLAUDE_DEFAULT_MODEL}\n\
         \n\
         # Nexorin / OpenAI-compatible API\n\
         nexorin_api_key=\n\
         nexorin_base_url={NEXORIN_DEFAULT_BASE}\n\
         nexorin_model={NEXORIN_DEFAULT_MODEL}\n"
    );
    fs::write(&path, template).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Ensures `ai.conf` exists and opens Windows Explorer with the file selected.
pub fn open_config_in_explorer() -> Result<PathBuf, String> {
    let path = ensure_config_template()?;
    let arg = format!("/select,{}", path.display());
    Command::new("explorer.exe")
        .arg(arg)
        .spawn()
        .map_err(|e| format!("Failed to open Explorer: {e}"))?;
    Ok(path)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatRole {
    User,
    Assistant,
}

#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub role: ChatRole,
    pub text: String,
    /// Human-readable summaries of UI/hardware actions executed for this message.
    pub actions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AiAction {
    SwitchTab(String),
    SetLed {
        zone: String,
        mode: Option<String>,
        color: Option<(u8, u8, u8)>,
        brightness: Option<u8>,
        speed: Option<u8>,
        direction: Option<u8>,
        dazzle: Option<bool>,
        apply: bool,
    },
    SetCustomFx {
        effect: Option<String>,
        target: Option<String>,
        color_a: Option<(u8, u8, u8)>,
        color_b: Option<(u8, u8, u8)>,
        speed: Option<u8>,
        running: Option<bool>,
    },
    SetActuation {
        group: Option<String>,
        keys: Option<Vec<String>>,
        actuation_mm: Option<f32>,
        release_mm: Option<f32>,
        rt_enabled: Option<bool>,
        rt_press_mm: Option<f32>,
        rt_lift_mm: Option<f32>,
        top_dz_mm: Option<f32>,
        bottom_dz_mm: Option<f32>,
        apply: bool,
    },
    SetPolling {
        hz: u16,
    },
    SetProfile {
        profile_1based: u8,
    },
    SetDebounce {
        ms: u8,
    },
    SetOptions {
        os_mode: Option<u8>,
        wasd_swap: Option<bool>,
        anti_mistouch: Option<bool>,
        fn_layer: Option<bool>,
        rt_stability: Option<u8>,
    },
    SetSnapKey {
        keys: Vec<String>,
        enabled: bool,
    },
    SetSleep {
        bt_min: Option<u8>,
        rf_min: Option<u8>,
    },
    SavePreset {
        name: Option<String>,
    },
    ToggleLiveMonitor {
        enabled: bool,
    },
}

#[derive(Debug, Clone)]
pub struct ParsedReply {
    pub text: String,
    pub actions: Vec<AiAction>,
}

fn format_history_content(m: &ChatMessage) -> String {
    if m.role == ChatRole::Assistant && !m.actions.is_empty() {
        format!("{}\n[Applied: {}]", m.text, m.actions.join("; "))
    } else {
        m.text.clone()
    }
}

pub fn build_claude_chat_body(
    model: &str,
    system_prompt: &str,
    history: &[ChatMessage],
) -> Value {
    let messages: Vec<Value> = history
        .iter()
        .filter(|m| !m.text.trim().is_empty())
        .map(|m| {
            let role = match m.role {
                ChatRole::User => "user",
                ChatRole::Assistant => "assistant",
            };
            json!({ "role": role, "content": format_history_content(m) })
        })
        .collect();
    json!({
        "model": model,
        "max_tokens": 4096,
        "system": system_prompt,
        "messages": messages,
    })
}

pub fn build_openai_chat_body(
    model: &str,
    system_prompt: &str,
    history: &[ChatMessage],
) -> Value {
    let mut messages = Vec::with_capacity(history.len() + 1);
    messages.push(json!({ "role": "system", "content": system_prompt }));
    for m in history {
        if m.text.trim().is_empty() {
            continue;
        }
        let role = match m.role {
            ChatRole::User => "user",
            ChatRole::Assistant => "assistant",
        };
        messages.push(json!({ "role": role, "content": format_history_content(m) }));
    }
    json!({
        "model": model,
        "max_tokens": 4096,
        "messages": messages,
    })
}

fn parse_color_value(v: &Value) -> Option<(u8, u8, u8)> {
    if let Some(arr) = v.as_array()
        && arr.len() == 3
    {
        let r = arr[0].as_u64()?.min(255) as u8;
        let g = arr[1].as_u64()?.min(255) as u8;
        let b = arr[2].as_u64()?.min(255) as u8;
        return Some((r, g, b));
    }
    let s = v.as_str()?.trim();
    let lower = s.to_ascii_lowercase();
    let named = match lower.as_str() {
        "white" => Some((245, 247, 250)),
        "warm" | "warm white" => Some((255, 214, 165)),
        "ice" => Some((186, 230, 253)),
        "blue" | "cobalt" => Some((59, 130, 246)),
        "sky" => Some((56, 189, 248)),
        "cyan" | "aqua" | "teal" => Some((34, 211, 238)),
        "mint" => Some((90, 212, 192)),
        "green" | "emerald" => Some((16, 185, 129)),
        "lime" => Some((148, 232, 92)),
        "yellow" | "gold" => Some((250, 204, 21)),
        "amber" => Some((245, 158, 11)),
        "orange" => Some((249, 115, 22)),
        "coral" | "pink" | "rose" => Some((251, 113, 133)),
        "red" | "crimson" => Some((239, 68, 68)),
        "magenta" => Some((217, 70, 239)),
        "purple" | "violet" => Some((139, 92, 246)),
        "black" | "off" => Some((0, 0, 0)),
        _ => None,
    };
    if named.is_some() {
        return named;
    }
    let clean = s.trim_start_matches('#');
    if clean.len() == 6 {
        let r = u8::from_str_radix(&clean[0..2], 16).ok()?;
        let g = u8::from_str_radix(&clean[2..4], 16).ok()?;
        let b = u8::from_str_radix(&clean[4..6], 16).ok()?;
        return Some((r, g, b));
    }
    None
}

fn parse_action_obj(obj: &serde_json::Map<String, Value>) -> Option<AiAction> {
    let kind = obj.get("action").and_then(Value::as_str)?.trim().to_ascii_lowercase();
    let get_u8 = |k: &str| obj.get(k).and_then(Value::as_u64).map(|n| n.min(255) as u8);
    let get_f32 = |k: &str| obj.get(k).and_then(Value::as_f64).map(|n| n as f32);
    let get_bool = |k: &str| obj.get(k).and_then(Value::as_bool);
    let get_str = |k: &str| obj.get(k).and_then(Value::as_str).map(|s| s.trim().to_string());

    match kind.as_str() {
        "switch_tab" | "tab" => Some(AiAction::SwitchTab(get_str("tab")?)),
        "set_led" | "led" => {
            let color = obj.get("color").and_then(parse_color_value).or_else(|| {
                Some((get_u8("r")?, get_u8("g")?, get_u8("b")?))
            });
            Some(AiAction::SetLed {
                zone: get_str("zone").unwrap_or_else(|| "main".to_string()),
                mode: get_str("mode").or_else(|| get_u8("mode").map(|m| m.to_string())),
                color,
                brightness: get_u8("brightness").map(|v| v.min(4)),
                speed: get_u8("speed").map(|v| v.min(4)),
                direction: get_u8("direction").map(|v| v.min(3)),
                dazzle: get_bool("dazzle"),
                apply: get_bool("apply").unwrap_or(true),
            })
        }
        "set_custom_fx" | "custom_fx" => Some(AiAction::SetCustomFx {
            effect: get_str("effect"),
            target: get_str("target"),
            color_a: obj.get("color_a").and_then(parse_color_value),
            color_b: obj.get("color_b").and_then(parse_color_value),
            speed: get_u8("speed").map(|v| v.min(3)),
            running: get_bool("running"),
        }),
        "set_actuation" | "actuation" => {
            let (group, keys) = match obj.get("keys") {
                Some(Value::String(s)) => (Some(s.trim().to_ascii_lowercase()), None),
                Some(Value::Array(arr)) => {
                    let list: Vec<String> = arr
                        .iter()
                        .filter_map(Value::as_str)
                        .map(|s| s.trim().to_string())
                        .collect();
                    (None, if list.is_empty() { None } else { Some(list) })
                }
                _ => (get_str("group").map(|s| s.to_ascii_lowercase()), None),
            };
            Some(AiAction::SetActuation {
                group,
                keys,
                actuation_mm: get_f32("actuation_mm").or_else(|| get_f32("press_mm")),
                release_mm: get_f32("release_mm").or_else(|| get_f32("lift_mm")),
                rt_enabled: get_bool("rt_enabled").or_else(|| get_bool("rapid_trigger")),
                rt_press_mm: get_f32("rt_press_mm"),
                rt_lift_mm: get_f32("rt_lift_mm"),
                top_dz_mm: get_f32("top_dz_mm"),
                bottom_dz_mm: get_f32("bottom_dz_mm"),
                apply: get_bool("apply").unwrap_or(true),
            })
        }
        "set_polling" | "polling" => {
            let hz = obj.get("hz").and_then(Value::as_u64)? as u16;
            Some(AiAction::SetPolling { hz })
        }
        "set_profile" | "profile" => {
            let p = get_u8("profile")?.clamp(1, 4);
            Some(AiAction::SetProfile { profile_1based: p })
        }
        "set_debounce" | "debounce" => {
            let ms = get_u8("ms")?.min(50);
            Some(AiAction::SetDebounce { ms })
        }
        "set_options" | "options" => Some(AiAction::SetOptions {
            os_mode: get_u8("os_mode").map(|v| v & 0x01),
            wasd_swap: get_bool("wasd_swap"),
            anti_mistouch: get_bool("anti_mistouch"),
            fn_layer: get_bool("fn_layer"),
            rt_stability: get_u8("rt_stability").map(|v| v.min(5)),
        }),
        "set_snap_key" | "snap_key" | "socd" => {
            let keys: Vec<String> = match obj.get("keys") {
                Some(Value::Array(arr)) => arr
                    .iter()
                    .filter_map(Value::as_str)
                    .map(|s| s.trim().to_string())
                    .collect(),
                Some(Value::String(s)) => match s.trim().to_ascii_lowercase().as_str() {
                    "ad" | "a+d" | "a_d" => vec!["A".to_string(), "D".to_string()],
                    "ws" | "w+s" | "w_s" => vec!["W".to_string(), "S".to_string()],
                    "lr" | "arrows" => vec!["←".to_string(), "→".to_string()],
                    "ud" => vec!["↑".to_string(), "↓".to_string()],
                    _ => vec![s.trim().to_string()],
                },
                _ => vec!["A".to_string(), "D".to_string()],
            };
            Some(AiAction::SetSnapKey {
                keys,
                enabled: get_bool("enabled").unwrap_or(true),
            })
        }
        "set_sleep" | "sleep" => Some(AiAction::SetSleep {
            bt_min: get_u8("bt_min").or_else(|| get_u8("bt")),
            rf_min: get_u8("rf_min").or_else(|| get_u8("rf")),
        }),
        "save_preset" => Some(AiAction::SavePreset {
            name: get_str("name"),
        }),
        "toggle_live_monitor" | "live_monitor" => Some(AiAction::ToggleLiveMonitor {
            enabled: get_bool("enabled").unwrap_or(true),
        }),
        _ => None,
    }
}

fn parse_actions_json(json_str: &str) -> Vec<AiAction> {
    let Ok(val) = serde_json::from_str::<Value>(json_str.trim()) else {
        return Vec::new();
    };
    match val {
        Value::Array(arr) => arr
            .iter()
            .filter_map(|v| v.as_object().and_then(parse_action_obj))
            .collect(),
        Value::Object(obj) => {
            if let Some(arr) = obj.get("actions").and_then(Value::as_array) {
                arr.iter()
                    .filter_map(|v| v.as_object().and_then(parse_action_obj))
                    .collect()
            } else {
                parse_action_obj(&obj).into_iter().collect()
            }
        }
        _ => Vec::new(),
    }
}

/// Extracts fenced ` ```actions ` (or ` ```json ` containing action objects) blocks from
/// an assistant reply and returns the cleaned prose alongside the parsed actions.
pub fn parse_assistant_reply(raw: &str) -> ParsedReply {
    let mut actions = Vec::new();
    let mut cleaned = String::new();
    let mut rest = raw;

    while let Some(start) = rest.find("```") {
        let before = &rest[..start];
        let after_fence = &rest[start + 3..];
        let Some(nl) = after_fence.find('\n') else {
            cleaned.push_str(rest);
            rest = "";
            break;
        };
        let lang = after_fence[..nl].trim().to_ascii_lowercase();
        let body_start = &after_fence[nl + 1..];
        let Some(end) = body_start.find("```") else {
            cleaned.push_str(rest);
            rest = "";
            break;
        };
        let block_body = &body_start[..end];
        let parsed = if lang == "actions" || lang == "action" || lang == "json" || lang.is_empty() {
            parse_actions_json(block_body)
        } else {
            Vec::new()
        };

        if !parsed.is_empty() {
            cleaned.push_str(before);
            actions.extend(parsed);
        } else {
            cleaned.push_str(before);
            cleaned.push_str("```");
            cleaned.push_str(&after_fence[..nl + 1 + end + 3]);
        }
        rest = &body_start[end + 3..];
    }
    cleaned.push_str(rest);

    let text = cleaned.trim().to_string();
    ParsedReply { text, actions }
}

pub fn parse_claude_response(raw: &str) -> Result<String, String> {
    let v: Value = serde_json::from_str(raw).map_err(|e| format!("Invalid JSON: {e}"))?;
    if let Some(err) = v.get("error").and_then(|e| e.get("message")).and_then(Value::as_str) {
        return Err(err.to_string());
    }
    v.get("content")
        .and_then(Value::as_array)
        .and_then(|arr| arr.iter().find_map(|item| item.get("text").and_then(Value::as_str)))
        .map(str::to_string)
        .ok_or_else(|| "Unexpected Claude response format".to_string())
}

pub fn parse_openai_response(raw: &str) -> Result<String, String> {
    let v: Value = serde_json::from_str(raw).map_err(|e| format!("Invalid JSON: {e}"))?;
    if let Some(err) = v.get("error").and_then(|e| e.get("message")).and_then(Value::as_str) {
        return Err(err.to_string());
    }
    v.get("choices")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| "Unexpected Nexorin/OpenAI response format".to_string())
}

pub fn parse_models_list(raw: &str) -> Result<Vec<String>, String> {
    let v: Value = serde_json::from_str(raw).map_err(|e| format!("Invalid JSON: {e}"))?;
    if let Some(err) = v.get("error").and_then(|e| e.get("message")).and_then(Value::as_str) {
        return Err(err.to_string());
    }
    let mut ids: Vec<String> = v
        .get("data")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|item| item.get("id").and_then(Value::as_str))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    if ids.is_empty() {
        return Err("No models returned by endpoint".to_string());
    }
    ids.sort();
    ids.dedup();
    Ok(ids)
}

fn curl_get(url: &str, headers: &[(&str, &str)]) -> Result<String, String> {
    let mut cfg = String::new();
    cfg.push_str(&format!("url = \"{url}\"\n"));
    cfg.push_str("request = \"GET\"\n");
    for (k, v) in headers {
        let escaped = v.replace('\\', "\\\\").replace('"', "\\\"");
        cfg.push_str(&format!("header = \"{k}: {escaped}\"\n"));
    }

    let mut cmd = Command::new("curl.exe");
    cmd.args(["--silent", "--show-error", "--max-time", "15", "--config", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to launch curl.exe: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(cfg.as_bytes());
    }

    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("HTTP GET failed: {}", err.trim()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

pub fn fetch_models(cfg: &AiConfig) -> Result<Vec<String>, String> {
    if !cfg.active_key_present() {
        return Err(format!("No API key configured for {}", cfg.provider.label()));
    }
    match cfg.provider {
        AiProvider::Claude => {
            let raw = curl_get(
                CLAUDE_MODELS_ENDPOINT,
                &[
                    ("x-api-key", cfg.claude_api_key.trim()),
                    ("anthropic-version", "2023-06-01"),
                ],
            )?;
            parse_models_list(&raw)
        }
        AiProvider::Nexorin => {
            let base = cfg.nexorin_base_url.trim().trim_end_matches('/');
            let url = format!("{base}/models");
            let auth = format!("Bearer {}", cfg.nexorin_api_key.trim());
            let raw = curl_get(&url, &[("Authorization", &auth)])?;
            parse_models_list(&raw)
        }
    }
}

fn curl_post_json(url: &str, headers: &[(&str, &str)], body_json: &str) -> Result<String, String> {
    // Write body to a unique temp file so stdin can carry curl config headers safely without leaking API keys.
    let seq = REQ_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_path = std::env::temp_dir().join(format!(
        "rustmaker_ai_{}_{}.json",
        std::process::id(),
        seq
    ));
    fs::write(&tmp_path, body_json).map_err(|e| e.to_string())?;

    let mut cfg = String::new();
    cfg.push_str(&format!("url = \"{url}\"\n"));
    cfg.push_str("request = \"POST\"\n");
    cfg.push_str("header = \"Content-Type: application/json\"\n");
    for (k, v) in headers {
        let escaped = v.replace('\\', "\\\\").replace('"', "\\\"");
        cfg.push_str(&format!("header = \"{k}: {escaped}\"\n"));
    }
    let tmp_str = tmp_path.to_string_lossy().replace('\\', "/");
    cfg.push_str(&format!("data-binary = \"@{tmp_str}\"\n"));

    let mut cmd = Command::new("curl.exe");
    cmd.args(["--silent", "--show-error", "--max-time", "60", "--config", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to launch curl.exe: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(cfg.as_bytes());
    }

    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    let _ = fs::remove_file(&tmp_path);

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!("HTTP request failed: {}", err.trim()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

pub fn chat_assistant(
    cfg: &AiConfig,
    system_prompt: &str,
    history: &[ChatMessage],
) -> Result<String, String> {
    if !cfg.active_key_present() {
        return Err(format!(
            "No API key configured for {}. Open settings (gear icon) to edit {} or set env var.",
            cfg.provider.label(),
            config_path().display()
        ));
    }

    match cfg.provider {
        AiProvider::Claude => {
            let body =
                build_claude_chat_body(&cfg.claude_model, system_prompt, history).to_string();
            let raw = curl_post_json(
                CLAUDE_ENDPOINT,
                &[
                    ("x-api-key", cfg.claude_api_key.trim()),
                    ("anthropic-version", "2023-06-01"),
                ],
                &body,
            )?;
            parse_claude_response(&raw)
        }
        AiProvider::Nexorin => {
            let base = cfg.nexorin_base_url.trim().trim_end_matches('/');
            let url = format!("{base}/chat/completions");
            let auth = format!("Bearer {}", cfg.nexorin_api_key.trim());
            let body =
                build_openai_chat_body(&cfg.nexorin_model, system_prompt, history).to_string();
            let raw = curl_post_json(&url, &[("Authorization", &auth)], &body)?;
            parse_openai_response(&raw)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_claude_and_openai_responses() {
        let claude = r#"{"content":[{"type":"text","text":"Set WASD to 0.40 mm."}]}"#;
        assert_eq!(parse_claude_response(claude).unwrap(), "Set WASD to 0.40 mm.");

        let openai = r#"{"choices":[{"message":{"content":"Try 1.80 mm for typing."}}]}"#;
        assert_eq!(
            parse_openai_response(openai).unwrap(),
            "Try 1.80 mm for typing."
        );
    }

    #[test]
    fn parses_models_list() {
        let raw = r#"{"data":[{"id":"claude-sonnet-5-6"},{"id":"claude-haiku-5-5"}]}"#;
        let models = parse_models_list(raw).unwrap();
        assert_eq!(models.len(), 2);
        assert_eq!(models[0], "claude-haiku-5-5");
    }

    #[test]
    fn surfaces_api_error_messages() {
        let err = r#"{"error":{"message":"invalid x-api-key"}}"#;
        assert_eq!(parse_claude_response(err).unwrap_err(), "invalid x-api-key");
        assert_eq!(parse_openai_response(err).unwrap_err(), "invalid x-api-key");
    }

    #[test]
    fn parses_action_blocks_and_strips_from_reply() {
        let raw = "Done! I set WASD for FPS and turned your LEDs cyan.\n\n```actions\n[\n  {\"action\": \"set_actuation\", \"keys\": \"wasd\", \"actuation_mm\": 0.4, \"rt_enabled\": true, \"rt_press_mm\": 0.15, \"rt_lift_mm\": 0.15},\n  {\"action\": \"set_led\", \"zone\": \"both\", \"mode\": \"constant\", \"color\": \"#22D3EE\", \"brightness\": 4},\n  {\"action\": \"set_polling\", \"hz\": 8000}\n]\n```";
        let parsed = parse_assistant_reply(raw);
        assert_eq!(
            parsed.text,
            "Done! I set WASD for FPS and turned your LEDs cyan."
        );
        assert_eq!(parsed.actions.len(), 3);
        assert_eq!(
            parsed.actions[0],
            AiAction::SetActuation {
                group: Some("wasd".to_string()),
                keys: None,
                actuation_mm: Some(0.4),
                release_mm: None,
                rt_enabled: Some(true),
                rt_press_mm: Some(0.15),
                rt_lift_mm: Some(0.15),
                top_dz_mm: None,
                bottom_dz_mm: None,
                apply: true,
            }
        );
        assert_eq!(
            parsed.actions[1],
            AiAction::SetLed {
                zone: "both".to_string(),
                mode: Some("constant".to_string()),
                color: Some((0x22, 0xD3, 0xEE)),
                brightness: Some(4),
                speed: None,
                direction: None,
                dazzle: None,
                apply: true,
            }
        );
        assert_eq!(parsed.actions[2], AiAction::SetPolling { hz: 8000 });
    }
}
