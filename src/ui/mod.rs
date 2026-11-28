//! UI layer: shared view state plus the individual panes.

pub mod about;
pub mod chat;
pub mod composer;
pub mod file_picker;
pub mod highlight;
pub mod markdown;
pub mod model_picker;
pub mod render;
pub mod settings;
pub mod shell;
pub mod sidebar;
pub mod widgets;

use std::path::PathBuf;
use std::time::Instant;
use std::sync::mpsc::Receiver;


use crate::files::DirEntryInfo;
use crate::model::Attachment;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Chat,
    Settings,
    About,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToastKind {
    Success,
    Error,
    Info,
}

pub struct Toast {
    pub text: String,
    pub kind: ToastKind,
    pub at: Instant,
}

pub struct Streaming {
    pub conv_id: String,
    pub message_id: String,
    pub cancel_requested: bool,
}

#[derive(Clone, Debug)]
pub struct SearchHit {
    pub id: String,
    pub title: String,
    pub snippet: String,
    pub updated_at: i64,
}

pub struct FileBrowser {
    pub dir: PathBuf,
    pub entries: Vec<DirEntryInfo>,
    pub error: Option<String>,
}

/// Everything that is purely presentational.
pub struct ViewState {
    pub screen: Screen,
    pub sidebar_open: bool,
    pub search: String,
    pub search_hits: Vec<SearchHit>,
    pub search_rx: Option<Receiver<Vec<SearchHit>>>,
    pub search_generation: u64,
    pub renaming: Option<(String, String)>,
    pub confirm_delete: Option<String>,
    pub confirm_clear: bool,
    pub confirm_remove_key: bool,
    pub model_picker_open: bool,
    pub model_query: String,
    pub key_input: String,
    pub editing: Option<(String, String)>,
    pub composer: String,
    pub attachments: Vec<Attachment>,
    pub file_browser: Option<FileBrowser>,
    pub streaming: Option<Streaming>,
    pub toast: Option<Toast>,
    pub scroll_to_bottom: bool,
    pub show_all_messages: bool,
    pub focus_composer: bool,
}

impl ViewState {
    pub fn new() -> Self {
        Self {
            screen: Screen::Chat,
            sidebar_open: true,
            search: String::new(),
            search_hits: Vec::new(),
            search_rx: None,
            search_generation: 0,
            renaming: None,
            confirm_delete: None,
            confirm_clear: false,
            confirm_remove_key: false,
            model_picker_open: false,
            model_query: String::new(),
            key_input: String::new(),
            editing: None,
            composer: String::new(),
            attachments: Vec::new(),
            file_browser: None,
            streaming: None,
            toast: None,
            scroll_to_bottom: false,
            show_all_messages: false,
            focus_composer: false,
        }
    }

    pub fn is_streaming(&self) -> bool {
        self.streaming.is_some()
    }
}

impl Default for ViewState {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    NewChat,
    OpenConversation(String),
    DeleteConversation(String),
    RenameConversation { id: String, title: String },
    ToggleSidebar,
    SetScreen(Screen),
    SelectModel(String),
    RefreshModels,
    SaveKey,
    RemoveKey,
    Send,
    Stop,
    Regenerate,
    BeginEdit(String),
    CommitEdit { id: String, text: String },
    CancelEdit,
    CopyText(String),
    OpenUrl(String),
    AttachFile(PathBuf),
    RemoveAttachment(usize),
    ClearConversations,
    ResetSettings,
    OpenFileBrowser,
    CloseFileBrowser,
    BrowseDir(PathBuf),
    BrowseUp,
    RetryLast,
    ToggleShowAllMessages,
}
