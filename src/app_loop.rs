//! Frame loop: polls the network worker, routes UI actions, manages generation.

use std::path::PathBuf;
use std::sync::mpsc::channel;

use eframe::egui::Context;

use crate::api::{ApiError, ChatRequest, ChatTurn};
use crate::app::{App, ConnStatus};
use crate::files;
use crate::model::{Conversation, Message, ModelInfo, Role, Settings};
use crate::platform;
use crate::ui::{Action, FileBrowser, Screen, SearchHit, Streaming, ToastKind};
use crate::util;
use crate::worker::{Command, Event};

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.pump_worker(ctx);
        self.poll_search();
        if self.theme_dirty {
            self.rebuild_theme(ctx);
        }

        crate::ui::shell::frame(self, ctx);
        self.dispatch(ctx);
        self.flush_settings();
        self.save_conversation(false);
    }
}

impl App {
    // ---- worker ---------------------------------------------------------

    fn pump_worker(&mut self, _ctx: &Context) {
        for event in self.worker.poll() {
            match event {
                Event::Models { result } => {
                    self.api.loading_models = false;
                    match result {
                        Ok(models) => {
                            self.api.models = models;
                            self.api.status = ConnStatus::Connected;
                            self.api.detail.clear();
                            self.api.models_loaded_at = Some(util::now_unix());
                            let known: Vec<String> =
                                self.api.models.iter().map(|m| m.id.clone()).collect();
                            let fallback = known.first().cloned();
                            if self
                                .settings
                                .default_model
                                .as_ref()
                                .map(|id| !known.contains(id))
                                .unwrap_or(false)
                            {
                                self.settings.default_model = fallback.clone();
                                self.settings_dirty = true;
                            }
                            if let Some(conv) = &mut self.conv {
                                if conv.model.is_empty() {
                                    conv.model = fallback.clone().unwrap_or_default();
                                }
                            }
                        }
                        Err(error) => {
                            self.api.models.clear();
                            self.api.detail = format!("{} {}", error.title(), error.detail());
                            self.api.status = match error {
                                ApiError::MissingKey => ConnStatus::NoKey,
                                _ => ConnStatus::Failed,
                            };
                        }
                    }
                }
                Event::ChatDelta { chat_id, text } => {
                    if let Some(conv) = &mut self.conv {
                        if let Some(message) = conv.messages.iter_mut().find(|m| m.id == chat_id) {
                            message.content.push_str(&text);
                            conv.updated_at = util::now_unix();
                        }
                    }
                }
                Event::ChatDone {
                    chat_id,
                    usage,
                    elapsed_ms,
                } => {
                    let cancelled = self
                        .view
                        .streaming
                        .as_ref()
                        .map(|s| s.cancel_requested)
                        .unwrap_or(false);
                    if let Some(conv) = &mut self.conv {
                        if let Some(message) = conv.messages.iter_mut().find(|m| m.id == chat_id) {
                            message.prompt_tokens = usage.prompt_tokens;
                            message.completion_tokens = usage.completion_tokens;
                            message.duration_ms = elapsed_ms;
                            message.stopped = cancelled;
                            if message.content.trim().is_empty() && !cancelled {
                                message.error = Some(
                                    "The model returned an empty response. Try again or switch models."
                                        .into(),
                                );
                            }
                        }
                        conv.updated_at = util::now_unix();
                    }
                    self.view.streaming = None;
                    self.save_conversation(true);
                    if cancelled {
                        self.toast("Generation stopped.", ToastKind::Info);
                    }
                }
                Event::ChatFailed { chat_id, error } => {
                    let text = format!("{}\n\n{}", error.title(), error.detail());
                    match error {
                        ApiError::InvalidKey(_) => {
                            self.api.status = ConnStatus::Failed;
                            self.api.detail = error.detail();
                        }
                        ApiError::RateLimited { .. } => {
                            self.toast("Rate limited by the gateway — wait a moment.", ToastKind::Error);
                        }
                        _ => {}
                    }
                    if let Some(conv) = &mut self.conv {
                        if let Some(message) = conv.messages.iter_mut().find(|m| m.id == chat_id) {
                            message.error = Some(text);
                            if message.content.trim().is_empty() {
                                message.model = None;
                            }
                        }
                    }
                    self.view.streaming = None;
                    self.save_conversation(true);
                }
            }
        }
    }

    // ---- actions --------------------------------------------------------

    fn dispatch(&mut self, ctx: &Context) {
        let actions = std::mem::take(&mut self.actions);
        for action in actions {
            match action {
                Action::NewChat => self.new_chat(),
                Action::OpenConversation(id) => self.open_conversation(&id),
                Action::DeleteConversation(id) => self.delete_conversation(&id),
                Action::RenameConversation { id, title } => self.rename_conversation(&id, &title),
                Action::ToggleSidebar => {
                    self.view.sidebar_open = !self.view.sidebar_open;
                    self.settings.sidebar_collapsed = !self.view.sidebar_open;
                    self.settings_dirty = true;
                }
                Action::SetScreen(screen) => {
                    self.view.screen = screen;
                }
                Action::SelectModel(id) => {
                    if let Some(conv) = &mut self.conv {
                        conv.model = id.clone();
                    }
                    self.settings.default_model = Some(id.clone());
                    self.settings_dirty = true;
                    let label = self
                        .api
                        .model(&id)
                        .map(|m| m.label().to_string())
                        .unwrap_or_else(|| id.clone());
                    self.toast(format!("Using {label}"), ToastKind::Info);
                }
                Action::RefreshModels => self.refresh_models(),
                Action::SaveKey => self.save_key(),
                Action::RemoveKey => self.remove_key(),
                Action::Send => self.send_message(),
                Action::Stop => self.stop_generation(),
                Action::Regenerate => self.regenerate(),
                Action::RetryLast => self.regenerate(),
                Action::BeginEdit(id) => {
                    let content = self
                        .conv
                        .as_ref()
                        .and_then(|c| c.messages.iter().find(|m| m.id == id))
                        .map(|m| m.content.clone());
                    if let Some(content) = content {
                        self.view.editing = Some((id, content));
                    }
                }
                Action::CommitEdit { id, text } => self.commit_edit(&id, text),
                Action::CancelEdit => self.view.editing = None,
                Action::CopyText(text) => {
                    ctx.copy_text(text);
                    self.toast("Copied to clipboard.", ToastKind::Success);
                }
                Action::OpenUrl(url) => platform::open_url(&url),
                Action::AttachFile(path) => self.attach_file(path),
                Action::RemoveAttachment(index) => {
                    if index < self.view.attachments.len() {
                        self.view.attachments.remove(index);
                    }
                }
                Action::ClearConversations => self.clear_conversations(),
                Action::ResetSettings => {
                    let theme = self.settings.theme;
                    let scale = self.settings.font_scale;
                    self.settings = Settings {
                        theme,
                        font_scale: scale,
                        ..Default::default()
                    };
                    self.settings_dirty = true;
                    self.theme_dirty = true;
                    self.toast("Settings reset to defaults.", ToastKind::Success);
                }
                Action::OpenFileBrowser => self.open_file_browser(files::home_dir()),
                Action::CloseFileBrowser => self.view.file_browser = None,
                Action::BrowseDir(path) => self.open_file_browser(path),
                Action::BrowseUp => {
                    if let Some(browser) = &self.view.file_browser {
                        if let Some(parent) = browser.dir.parent() {
                            let parent = parent.to_path_buf();
                            self.open_file_browser(parent);
                        }
                    }
                }
                Action::ToggleShowAllMessages => {
                    self.view.show_all_messages = !self.view.show_all_messages;
                }
            }
        }
    }

    pub(crate) fn open_file_browser(&mut self, dir: PathBuf) {
        let (entries, error) = match files::list_dir(&dir) {
            Ok(entries) => (entries, None),
            Err(err) => (Vec::new(), Some(err)),
        };
        self.view.file_browser = Some(FileBrowser {
            dir,
            entries,
            error,
        });
    }

    fn attach_file(&mut self, path: PathBuf) {
        if path.is_dir() {
            self.open_file_browser(path);
            return;
        }
        let attachment = files::build_attachment(&path);
        if let Some(error) = &attachment.error {
            self.toast(error.clone(), ToastKind::Error);
            return;
        }
        let total = files::total_bytes(&self.view.attachments);
        if total + attachment.content.len() > files::MAX_TOTAL_BYTES {
            self.toast(
                format!(
                    "That would exceed the {} attachment limit for one message.",
                    util::human_bytes(files::MAX_TOTAL_BYTES as u64)
                ),
                ToastKind::Error,
            );
            return;
        }
        let name = attachment.name.clone();
        let size = util::human_bytes(attachment.bytes as u64);
        self.view.attachments.push(attachment);
        self.toast(format!("Attached {name} ({size})."), ToastKind::Success);
    }

    fn flush_settings(&mut self) {
        if self.settings_dirty {
            self.persist_settings();
        }
    }

    // ---- generation -----------------------------------------------------

    fn stop_generation(&mut self) {
        if let Some(streaming) = &mut self.view.streaming {
            streaming.cancel_requested = true;
            let id = streaming.message_id.clone();
            self.worker.cancel(&id);
        }
    }

    fn send_message(&mut self) {
        if self.view.is_streaming() {
            return;
        }
        if !self.api.has_key() {
            self.toast("Add your Vly API key in Settings first.", ToastKind::Error);
            self.view.screen = Screen::Settings;
            return;
        }
        let text = self.view.composer.trim().to_string();
        if text.is_empty() && self.view.attachments.is_empty() {
            return;
        }
        let Some(model) = self.active_model_id() else {
            self.toast("Choose a model first.", ToastKind::Error);
            self.view.model_picker_open = true;
            return;
        };
        if self.conv.is_none() {
            self.conv = Some(Conversation::new(&model));
        }
        let attachments = std::mem::take(&mut self.view.attachments);
        if let Some(conv) = &mut self.conv {
            conv.model = model;
            let mut message = Message::new(Role::User, text);
            message.attachments = attachments;
            conv.push(message);
        }
        self.view.composer.clear();
        self.view.editing = None;
        self.start_generation();
    }

    fn regenerate(&mut self) {
        if self.view.is_streaming() {
            return;
        }
        let Some(conv) = &mut self.conv else {
            return;
        };
        while conv
            .messages
            .last()
            .map(|m| m.role == Role::Assistant)
            .unwrap_or(false)
        {
            conv.messages.pop();
        }
        if !conv.messages.iter().any(|m| m.role == Role::User) {
            return;
        }
        self.start_generation();
    }

    fn commit_edit(&mut self, id: &str, text: String) {
        let Some(conv) = &mut self.conv else {
            return;
        };
        let Some(index) = conv.messages.iter().position(|m| m.id == id) else {
            return;
        };
        conv.messages[index].content = text;
        conv.messages[index].created_at = util::now_unix();
        conv.messages[index].error = None;
        conv.messages.truncate(index + 1);
        self.view.editing = None;
        self.start_generation();
    }

    fn start_generation(&mut self) {
        let Some(key) = self.api.key.clone() else {
            self.toast("Add your Vly API key in Settings first.", ToastKind::Error);
            self.view.screen = Screen::Settings;
            return;
        };
        let Some(model) = self.active_model_id() else {
            self.toast("Choose a model first.", ToastKind::Error);
            self.view.model_picker_open = true;
            return;
        };
        let message_id = {
            let Some(conv) = self.conv.as_mut() else {
                return;
            };
            conv.model = model.clone();
            let mut placeholder = Message::new(Role::Assistant, "");
            placeholder.model = Some(model.clone());
            let id = placeholder.id.clone();
            conv.push(placeholder);
            id
        };

        let (request, conv_id) = {
            let Some(conv) = self.conv.as_ref() else {
                return;
            };
            (
                build_request(&self.settings, &self.api.models, &model, conv),
                conv.id.clone(),
            )
        };

        self.view.streaming = Some(Streaming {
            conv_id,
            message_id: message_id.clone(),
            cancel_requested: false,
        });
        self.view.scroll_to_bottom = true;
        self.save_conversation(true);
        self.worker.send(Command::Chat {
            chat_id: message_id,
            key,
            request,
        });
    }

    // ---- search ---------------------------------------------------------

    pub(crate) fn on_search_changed(&mut self) {
        let query = self.view.search.trim().to_lowercase();
        self.view.search_generation += 1;
        if query.chars().count() < 2 {
            self.view.search_hits.clear();
            self.view.search_rx = None;
            return;
        }
        let (tx, rx) = channel();
        let dir = self.store.root().join("conversations");
        let metas = self.convs.clone();
        std::thread::Builder::new()
            .name("vly-search".into())
            .spawn(move || {
                let mut hits = Vec::new();
                for meta in metas {
                    let path = dir.join(format!("{}.json", meta.id));
                    let Ok(text) = std::fs::read_to_string(&path) else {
                        continue;
                    };
                    let Ok(conv) = serde_json::from_str::<Conversation>(&text) else {
                        continue;
                    };
                    if let Some(snippet) = match_conversation(&conv, &query) {
                        hits.push(SearchHit {
                            id: conv.id.clone(),
                            title: conv.title.clone(),
                            snippet,
                            updated_at: conv.updated_at,
                        });
                    }
                }
                hits.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
                let _ = tx.send(hits);
            })
            .ok();
        self.view.search_rx = Some(rx);
    }

    fn poll_search(&mut self) {
        let received = self
            .view
            .search_rx
            .as_ref()
            .and_then(|rx| rx.try_recv().ok());
        if let Some(hits) = received {
            self.view.search_hits = hits;
            self.view.search_rx = None;
        }
    }
}

/// Case-insensitive match over title and messages; returns a snippet around the
/// first hit so the sidebar can show why a conversation matched.
fn match_conversation(conv: &Conversation, needle: &str) -> Option<String> {
    if conv.title.to_lowercase().contains(needle) {
        return Some("Title match".to_string());
    }
    for message in conv.messages.iter().rev() {
        let haystack = message.content.to_lowercase();
        if let Some(position) = haystack.find(needle) {
            let chars: Vec<char> = message.content.chars().collect();
            let start_byte = message.content[..position].chars().count();
            let from = start_byte.saturating_sub(28);
            let to = (start_byte + needle.chars().count() + 42).min(chars.len());
            let snippet: String = chars[from..to].iter().collect();
            return Some(snippet.replace('\n', " "));
        }
    }
    None
}

/// Build the request for the conversation's context window.
fn build_request(
    settings: &Settings,
    models: &[ModelInfo],
    model_id: &str,
    conv: &Conversation,
) -> ChatRequest {
    let info = models.iter().find(|m| m.id == model_id);
    let temperature = if info.map(|m| m.supports_temperature).unwrap_or(true) {
        Some(settings.temperature)
    } else {
        None
    };
    let max_tokens = if info.map(|m| m.supports_max_tokens).unwrap_or(true) {
        settings.max_tokens.map(|value| {
            let limit = info
                .and_then(|m| m.max_output_tokens)
                .unwrap_or(200_000)
                .min(200_000);
            value.min(limit as u32)
        })
    } else {
        None
    };

    let mut turns: Vec<ChatTurn> = Vec::new();
    let system = settings.system_prompt.trim();
    if !system.is_empty() {
        turns.push(ChatTurn {
            role: "system",
            content: system.to_string(),
        });
    }

    // Walk backwards so the newest context always survives the budget.
    let mut budget = settings.context_chars;
    let mut selected: Vec<&Message> = Vec::new();
    for message in conv.messages.iter().rev() {
        if message.role == Role::System {
            continue;
        }
        if message.role == Role::Assistant && message.content.trim().is_empty() {
            continue;
        }
        let cost = message.content.chars().count() + 16;
        if cost > budget && !selected.is_empty() {
            break;
        }
        budget = budget.saturating_sub(cost);
        selected.push(message);
        if budget == 0 {
            break;
        }
    }
    selected.reverse();

    for message in selected {
        let mut content = message.content.clone();
        if message.role == Role::User && !message.attachments.is_empty() {
            content.push_str(&files::render_context(&message.attachments));
        }
        if content.trim().is_empty() {
            continue;
        }
        turns.push(ChatTurn {
            role: message.role.as_api(),
            content,
        });
    }

    ChatRequest {
        model: model_id.to_string(),
        messages: turns,
        temperature,
        max_tokens,
        stream: settings.stream,
    }
}
