//! Core data types: messages, conversations, settings and model metadata.

use serde::{Deserialize, Serialize};

use crate::util;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    System,
    User,
    Assistant,
}

impl Role {
    /// The name used on the wire for the OpenAI-compatible gateway.
    pub fn as_api(self) -> &'static str {
        match self {
            Role::System => "system",
            Role::User => "user",
            Role::Assistant => "assistant",
        }
    }

}

/// A local file the user chose to include as context for one message.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Attachment {
    pub path: String,
    pub name: String,
    pub bytes: usize,
    pub truncated: bool,
    #[serde(default)]
    pub language: String,
    #[serde(default)]
    pub content: String,
    /// Set when the file could not be read; shown in the UI instead of failing the send.
    #[serde(default)]
    pub error: Option<String>,
}

impl Attachment {
    pub fn summary(&self) -> String {
        let size = util::human_bytes(self.bytes as u64);
        if self.truncated {
            format!("{} · {size} (truncated)", self.name)
        } else {
            format!("{} · {size}", self.name)
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Message {
    pub id: String,
    pub role: Role,
    pub content: String,
    pub created_at: i64,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    /// Set when generation for this message failed; the text stays as partial output.
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub prompt_tokens: u32,
    #[serde(default)]
    pub completion_tokens: u32,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub stopped: bool,
}

impl Message {
    pub fn new(role: Role, content: impl Into<String>) -> Self {
        Self {
            id: util::new_id("msg"),
            role,
            content: content.into(),
            created_at: util::now_unix(),
            model: None,
            attachments: Vec::new(),
            error: None,
            prompt_tokens: 0,
            completion_tokens: 0,
            duration_ms: 0,
            stopped: false,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Conversation {
    pub id: String,
    pub title: String,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub messages: Vec<Message>,
}

impl Conversation {
    pub fn new(model: &str) -> Self {
        let now = util::now_unix();
        Self {
            id: util::new_id("conv"),
            title: "New chat".to_string(),
            created_at: now,
            updated_at: now,
            model: model.to_string(),
            messages: Vec::new(),
        }
    }

    pub fn push(&mut self, message: Message) {
        self.updated_at = util::now_unix();
        self.messages.push(message);
        if self.title == "New chat" {
            if let Some(title) = self.derive_title() {
                self.title = title;
            }
        }
    }

    /// Derive a conversation title from the first user message.
    pub fn derive_title(&self) -> Option<String> {
        self.messages
            .iter()
            .find(|m| m.role == Role::User)
            .map(|m| {
                let text = util::first_line(&m.content, 60);
                if text.is_empty() {
                    "New chat".to_string()
                } else {
                    text
                }
            })
            .filter(|t| !t.is_empty())
    }

    pub fn touch(&mut self) {
        self.updated_at = util::now_unix();
        if self.title.trim().is_empty() {
            self.title = "New chat".to_string();
        }
    }

    pub fn to_meta(&self) -> ConversationMeta {
        ConversationMeta {
            id: self.id.clone(),
            title: self.title.clone(),
            created_at: self.created_at,
            updated_at: self.updated_at,
            model: self.model.clone(),
            message_count: self.messages.len(),
            preview: self
                .messages
                .iter()
                .rev()
                .map(|m| util::first_line(&m.content, 120))
                .find(|p| !p.is_empty())
                .unwrap_or_default(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ConversationMeta {
    pub id: String,
    pub title: String,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub message_count: usize,
    #[serde(default)]
    pub preview: String,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    System,
    Dark,
    Light,
}

impl ThemeMode {
    pub const ALL: [ThemeMode; 3] = [ThemeMode::System, ThemeMode::Dark, ThemeMode::Light];

    pub fn label(self) -> &'static str {
        match self {
            ThemeMode::System => "System",
            ThemeMode::Dark => "Dark",
            ThemeMode::Light => "Light",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Settings {
    #[serde(default)]
    pub theme: ThemeMode,
    /// Multiplier applied to every font size (0.85 – 1.4).
    #[serde(default = "one")]
    pub font_scale: f32,
    #[serde(default)]
    pub default_model: Option<String>,
    #[serde(default)]
    pub system_prompt: String,
    #[serde(default = "default_temperature")]
    pub temperature: f32,
    #[serde(default)]
    pub max_tokens: Option<u32>,
    #[serde(default = "yes")]
    pub stream: bool,
    #[serde(default = "yes")]
    pub send_on_enter: bool,
    #[serde(default)]
    pub sidebar_collapsed: bool,
    #[serde(default = "default_context_chars")]
    pub context_chars: usize,
    #[serde(default)]
    pub last_conversation: Option<String>,
    #[serde(default = "yes")]
    pub show_timestamps: bool,
    #[serde(default)]
    pub reduce_motion: bool,
    #[serde(default)]
    pub last_seen_version: String,
}

fn one() -> f32 {
    1.0
}
fn yes() -> bool {
    true
}
fn default_temperature() -> f32 {
    0.7
}
fn default_context_chars() -> usize {
    48_000
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            font_scale: 1.0,
            default_model: None,
            system_prompt: String::new(),
            temperature: default_temperature(),
            max_tokens: None,
            stream: yes(),
            send_on_enter: yes(),
            sidebar_collapsed: false,
            context_chars: default_context_chars(),
            last_conversation: None,
            show_timestamps: yes(),
            reduce_motion: false,
            last_seen_version: String::new(),
        }
    }
}

impl Settings {
    /// Clamp values that could make the UI unusable if a settings file was edited by hand.
    pub fn sanitize(&mut self) {
        if !self.font_scale.is_finite() {
            self.font_scale = 1.0;
        }
        self.font_scale = self.font_scale.clamp(0.85, 1.4);
        if !self.temperature.is_finite() {
            self.temperature = 0.7;
        }
        self.temperature = self.temperature.clamp(0.0, 2.0);
        self.context_chars = self.context_chars.clamp(4_000, 400_000);
        if let Some(max) = self.max_tokens {
            self.max_tokens = if max == 0 { None } else { Some(max.min(200_000)) };
        }
    }
}

/// Metadata for one gateway model. Every field except `id` is optional because the
/// gateway is free to omit information for models it proxies.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub provider: Option<String>,
    pub context_window: Option<u64>,
    pub max_output_tokens: Option<u64>,
    pub input_cost_per_million: Option<f64>,
    pub output_cost_per_million: Option<f64>,
    pub tags: Vec<String>,
    pub created: Option<i64>,
    pub supports_temperature: bool,
    pub supports_max_tokens: bool,
}

impl ModelInfo {
    pub fn label(&self) -> &str {
        if self.name.is_empty() {
            &self.id
        } else {
            &self.name
        }
    }

    pub fn provider_label(&self) -> String {
        match &self.provider {
            Some(p) if !p.is_empty() => title_case(p),
            _ => {
                // `provider/model` ids are common; fall back to the prefix.
                match self.id.split_once('/') {
                    Some((p, _)) if !p.is_empty() => title_case(p),
                    _ => "Vly Gateway".to_string(),
                }
            }
        }
    }

    pub fn context_label(&self) -> Option<String> {
        self.context_window.map(|c| format!("{}k ctx", (c as f64 / 1000.0).round() as u64))
    }

    pub fn cost_label(&self) -> Option<String> {
        match (self.input_cost_per_million, self.output_cost_per_million) {
            (Some(i), Some(o)) => Some(format!("${i:.2} / ${o:.2} per Mtok")),
            (Some(i), None) => Some(format!("${i:.2} in / Mtok")),
            (None, Some(o)) => Some(format!("${o:.2} out / Mtok")),
            _ => None,
        }
    }

    pub fn matches(&self, needle: &str) -> bool {
        if needle.is_empty() {
            return true;
        }
        let needle = needle.to_lowercase();
        self.id.to_lowercase().contains(&needle)
            || self.name.to_lowercase().contains(&needle)
            || self
                .description
                .as_deref()
                .unwrap_or("")
                .to_lowercase()
                .contains(&needle)
            || self
                .provider
                .as_deref()
                .unwrap_or("")
                .to_lowercase()
                .contains(&needle)
            || self.tags.iter().any(|t| t.to_lowercase().contains(&needle))
    }
}

pub fn title_case(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut upper = true;
    for ch in s.chars() {
        if ch == '-' || ch == '_' || ch == '/' {
            out.push(' ');
            upper = true;
        } else if upper {
            out.extend(ch.to_uppercase());
            upper = false;
        } else {
            out.push(ch);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_conversation_gets_a_title_after_first_user_message() {
        let mut c = Conversation::new("gpt-5");
        assert_eq!(c.title, "New chat");
        c.push(Message::new(Role::User, "Explain bimodal trees\nwith examples"));
        assert_eq!(c.title, "Explain bimodal trees");
        assert_eq!(c.to_meta().message_count, 1);
    }

    #[test]
    fn blank_settings_are_sanitized() {
        let mut s = Settings {
            font_scale: 99.0,
            temperature: f32::NAN,
            context_chars: 1,
            max_tokens: Some(0),
            ..Default::default()
        };
        s.sanitize();
        assert_eq!(s.font_scale, 1.4);
        assert_eq!(s.temperature, 0.7);
        assert_eq!(s.context_chars, 4_000);
        assert_eq!(s.max_tokens, None);
    }

    #[test]
    fn model_search_matches_id_name_and_provider() {
        let m = ModelInfo {
            id: "anthropic/claude-sonnet-4".into(),
            name: "Claude Sonnet 4".into(),
            provider: Some("anthropic".into()),
            tags: vec!["vision".into()],
            ..Default::default()
        };
        assert!(m.matches("claude"));
        assert!(m.matches("ANTHROPIC"));
        assert!(m.matches("vision"));
        assert!(!m.matches("gemini"));
        assert_eq!(m.provider_label(), "Anthropic");
    }

    #[test]
    fn role_serializes_lowercase() {
        let json = serde_json::to_string(&Role::Assistant).unwrap();
        assert_eq!(json, "\"assistant\"");
        assert_eq!(Role::User.as_api(), "user");
    }

    #[test]
    fn old_settings_json_loads_with_defaults() {
        let s: Settings = serde_json::from_str(r#"{"theme":"light","font_scale":1.1}"#).unwrap();
        assert_eq!(s.theme, ThemeMode::Light);
        assert!(s.stream);
        assert_eq!(s.temperature, 0.7);
    }
}
