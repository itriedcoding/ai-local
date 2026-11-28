//! Application state and the frame loop.

use std::time::{Duration, Instant};

use eframe::egui;

use crate::model::{Conversation, ConversationMeta, ModelInfo, Settings};
use crate::platform;
use crate::secrets;
use crate::storage::Store;
use crate::theme::{self, Sizes, Theme};
use crate::ui::{Action, ToastKind, ViewState};
use crate::worker::{Command, Worker};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ConnStatus {
    NoKey,
    Unknown,
    Checking,
    Connected,
    Failed,
}

pub struct ApiState {
    /// Held in memory only: never written to settings or logs.
    pub key: Option<String>,
    pub status: ConnStatus,
    pub detail: String,
    pub models: Vec<ModelInfo>,
    pub models_loaded_at: Option<i64>,
    pub loading_models: bool,
}

impl ApiState {
    pub fn has_key(&self) -> bool {
        self.key.as_ref().map(|k| !k.is_empty()).unwrap_or(false)
    }

    pub fn masked_key(&self) -> Option<String> {
        self.key.as_deref().map(secrets::mask)
    }

    pub fn model(&self, id: &str) -> Option<&ModelInfo> {
        self.models.iter().find(|m| m.id == id)
    }
}

pub struct App {
    pub store: Store,
    pub settings: Settings,
    pub theme: Theme,
    pub api: ApiState,
    pub convs: Vec<ConversationMeta>,
    pub conv: Option<Conversation>,
    pub worker: Worker,
    pub view: ViewState,
    pub actions: Vec<Action>,
    pub(crate) theme_dirty: bool,
    pub(crate) settings_dirty: bool,
    last_conv_save: Instant,
    started_at: Instant,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install_fonts(&cc.egui_ctx);

        let store = Store::new();
        let settings = store.load_settings();
        let palette = theme::Palette::for_mode(settings.theme);
        let sizes = Sizes::new(settings.font_scale);
        theme::build(&cc.egui_ctx, &palette, &sizes);

        let key = secrets::load().ok().flatten();
        let status = if key.is_some() {
            ConnStatus::Unknown
        } else {
            ConnStatus::NoKey
        };
        let api = ApiState {
            key,
            status,
            detail: String::new(),
            models: Vec::new(),
            models_loaded_at: None,
            loading_models: false,
        };

        let convs = store.load_index();
        let conv = settings
            .last_conversation
            .as_ref()
            .and_then(|id| store.load(id).ok());

        let repaint_ctx = cc.egui_ctx.clone();
        let worker = Worker::spawn(move || repaint_ctx.request_repaint());

        let mut view = ViewState::new();
        view.sidebar_open = !settings.sidebar_collapsed;

        let mut app = Self {
            store,
            settings,
            theme: Theme { palette, sizes },
            api,
            convs,
            conv,
            worker,
            view,
            actions: Vec::new(),
            theme_dirty: false,
            settings_dirty: false,
            last_conv_save: Instant::now(),
            started_at: Instant::now(),
        };

        if app.api.has_key() {
            app.refresh_models();
        }
        app.store.log(&format!(
            "started v{} ({}, {}), {} conversation(s) on disk",
            platform::version(),
            platform::build_profile(),
            platform::target_arch(),
            app.convs.len()
        ));
        app
    }

    // ---- model helpers ---------------------------------------------------

    /// The model used for the open conversation, falling back to the default.
    pub fn active_model_id(&self) -> Option<String> {
        self.conv
            .as_ref()
            .map(|c| c.model.clone())
            .filter(|m| !m.is_empty())
            .or_else(|| self.settings.default_model.clone())
            .or_else(|| self.api.models.first().map(|m| m.id.clone()))
    }

    pub fn active_model(&self) -> Option<ModelInfo> {
        self.active_model_id().and_then(|id| self.api.model(&id).cloned())
    }

    pub fn model_info(&self, id: &str) -> Option<ModelInfo> {
        self.api.model(id).cloned()
    }

    pub fn active_model_label(&self) -> String {
        match self.active_model_id() {
            Some(id) => self
                .model_info(&id)
                .map(|m| m.label().to_string())
                .unwrap_or(id),
            None => "Select a model".to_string(),
        }
    }

    /// Settings the selected model actually advertises.
    pub fn temperature_supported(&self) -> bool {
        self.active_model()
            .map(|m| m.supports_temperature)
            .unwrap_or(true)
    }

    pub fn max_tokens_supported(&self) -> bool {
        self.active_model()
            .map(|m| m.supports_max_tokens)
            .unwrap_or(true)
    }

    pub fn max_output_limit(&self) -> Option<u64> {
        self.active_model().and_then(|m| m.max_output_tokens)
    }

    // ---- key management --------------------------------------------------

    pub fn save_key(&mut self) {
        let key = self.view.key_input.trim().to_string();
        if key.is_empty() {
            self.toast("Paste your Vly API key first.", ToastKind::Error);
            return;
        }
        match secrets::save(&key) {
            Ok(()) => {
                self.api.key = Some(key);
                self.view.key_input.clear();
                self.api.status = ConnStatus::Checking;
                self.api.detail.clear();
                self.toast("API key saved to Windows Credential Manager.", ToastKind::Success);
                self.refresh_models();
            }
            Err(err) => {
                self.toast(err, ToastKind::Error);
            }
        }
    }

    pub fn remove_key(&mut self) {
        match secrets::delete() {
            Ok(()) => {
                self.api.key = None;
                self.api.models.clear();
                self.api.status = ConnStatus::NoKey;
                self.api.detail.clear();
                self.view.confirm_remove_key = false;
                self.toast("API key removed.", ToastKind::Success);
            }
            Err(err) => self.toast(err, ToastKind::Error),
        }
    }

    pub fn refresh_models(&mut self) {
        let Some(key) = self.api.key.clone().filter(|k| !k.is_empty()) else {
            self.api.status = ConnStatus::NoKey;
            self.api.detail = "Add your Vly API key to load models.".into();
            return;
        };
        self.api.loading_models = true;
        self.api.status = ConnStatus::Checking;
        self.worker.send(Command::ListModels { key });
    }

    // ---- feedback --------------------------------------------------------

    pub fn toast(&mut self, text: impl Into<String>, kind: ToastKind) {
        self.view.toast = Some(crate::ui::Toast {
            text: text.into(),
            kind,
            at: Instant::now(),
        });
    }

    // ---- settings --------------------------------------------------------

    pub fn mark_settings_dirty(&mut self) {
        self.settings_dirty = true;
        self.theme_dirty = true;
    }

    pub fn persist_settings(&mut self) {
        self.settings.sanitize();
        if let Err(err) = self.store.save_settings(&self.settings) {
            self.toast(format!("Could not save settings: {err}"), ToastKind::Error);
        }
        self.settings_dirty = false;
    }

    pub(crate) fn rebuild_theme(&mut self, ctx: &egui::Context) {
        self.theme = Theme {
            palette: theme::Palette::for_mode(self.settings.theme),
            sizes: Sizes::new(self.settings.font_scale),
        };
        theme::build(ctx, &self.theme.palette, &self.theme.sizes);
        self.theme_dirty = false;
    }


    // ---- conversations ---------------------------------------------------

    pub fn new_chat(&mut self) {
        self.view.streaming = None;
        let model = self
            .settings
            .default_model
            .clone()
            .or_else(|| self.api.models.first().map(|m| m.id.clone()))
            .unwrap_or_default();
        self.conv = Some(Conversation::new(&model));
        self.view.editing = None;
        self.view.composer.clear();
        self.view.attachments.clear();
        self.view.focus_composer = true;
        self.settings.last_conversation = None;
        self.settings_dirty = true;
    }

    pub fn open_conversation(&mut self, id: &str) {
        if self.conv.as_ref().map(|c| c.id == id).unwrap_or(false) {
            return;
        }
        match self.store.load(id) {
            Ok(conv) => {
                self.view.streaming = None;
                self.view.editing = None;
                self.settings.last_conversation = Some(conv.id.clone());
                self.settings_dirty = true;
                self.conv = Some(conv);
                self.view.scroll_to_bottom = true;
            }
            Err(err) => self.toast(err, ToastKind::Error),
        }
    }

    pub fn delete_conversation(&mut self, id: &str) {
        if self
            .view
            .streaming
            .as_ref()
            .map(|s| s.conv_id == id)
            .unwrap_or(false)
        {
            if let Some(streaming) = self.view.streaming.take() {
                self.worker.cancel(&streaming.message_id);
            }
        }
        match self.store.delete(id) {
            Ok(()) => {
                self.convs.retain(|c| c.id != id);
                if self.conv.as_ref().map(|c| c.id == id).unwrap_or(false) {
                    self.conv = None;
                    self.settings.last_conversation = None;
                    self.settings_dirty = true;
                }
                self.toast("Conversation deleted.", ToastKind::Success);
            }
            Err(err) => self.toast(err, ToastKind::Error),
        }
    }

    pub fn clear_conversations(&mut self) {
        match self.store.clear_all() {
            Ok(count) => {
                self.convs.clear();
                self.conv = None;
                self.view.streaming = None;
                self.settings.last_conversation = None;
                self.settings_dirty = true;
                self.persist_settings();
                self.toast(
                    format!("Removed {count} conversation{} from this PC.", if count == 1 { "" } else { "s" }),
                    ToastKind::Success,
                );
            }
            Err(err) => self.toast(err, ToastKind::Error),
        }
    }

    pub fn save_conversation(&mut self, force: bool) {
        if !force && self.last_conv_save.elapsed() < Duration::from_secs(2) {
            return;
        }
        if let Some(conv) = &self.conv {
            if conv.messages.is_empty() {
                return;
            }
            if let Err(err) = self.store.save(conv) {
                self.toast(err, ToastKind::Error);
                return;
            }
            let meta = conv.to_meta();
            match self.convs.iter_mut().find(|c| c.id == meta.id) {
                Some(existing) => *existing = meta,
                None => self.convs.push(meta),
            }
            self.convs.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        }
        self.last_conv_save = Instant::now();
    }

    pub fn rename_conversation(&mut self, id: &str, title: &str) {
        let title = title.trim();
        if title.is_empty() {
            return;
        }
        match self.store.rename(id, title) {
            Ok(()) => {
                if let Some(conv) = &mut self.conv {
                    if conv.id == id {
                        conv.title = title.to_string();
                    }
                }
                if let Some(meta) = self.convs.iter_mut().find(|c| c.id == id) {
                    meta.title = title.to_string();
                }
                self.toast("Renamed.", ToastKind::Success);
            }
            Err(err) => self.toast(err, ToastKind::Error),
        }
    }

    pub fn store_root(&self) -> &std::path::Path {
        self.store.root()
    }

    /// How long the app has been running, used by the About page.
    pub fn uptime(&self) -> Duration {
        self.started_at.elapsed()
    }
}
