//! Multi-session state for Meissa: live session slots (active + parked background tabs),
//! per-session UI state (drafts, scroll, undo/redo, tool selection), active-session snapshots
//! for the Inspector/Sidebar/Statusbar, and Inspector section navigation.

use std::sync::Arc;

use acrux::orbit::acp::SessionSummary;
use acrux::orbit::backend::BackendKind;
use acrux::orbit::core::TabHandle;
use acrux::orbit::notify::Watch;
use acrux::orbit::question;
use acrux::orbit::state::{AppState, ConnectionState};

/// Live status of an open session slot, matching Acrux's `ui::inspector::sessions::SessionStatus`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionStatus {
    Approval,
    Question,
    OutOfUsage,
    Working,
    Unread,
    Connecting,
    Error,
    Idle,
}

impl SessionStatus {
    pub fn from_state(s: &AppState, unread: bool) -> Self {
        if let Some(req) = &s.pending_permission {
            if !question::questions(req).is_empty() || question::is_choice(req) {
                Self::Question
            } else {
                Self::Approval
            }
        } else if s.out_of_tokens_notice().is_some() {
            Self::OutOfUsage
        } else if s.is_working() {
            Self::Working
        } else if unread {
            Self::Unread
        } else {
            match s.connection {
                ConnectionState::Connecting | ConnectionState::Reconnecting => Self::Connecting,
                ConnectionState::Error => Self::Error,
                ConnectionState::Connected | ConnectionState::Demo => Self::Idle,
            }
        }
    }

    pub fn glyph(self) -> &'static str {
        match self {
            Self::Approval => "!",
            Self::Question => "?",
            Self::OutOfUsage | Self::Error => "×",
            Self::Working | Self::Connecting => crate::ui::BUSY,
            Self::Unread => "●",
            Self::Idle => "○",
        }
    }

    pub fn needs_attention(self) -> bool {
        matches!(self, Self::Approval | Self::Question)
    }

    pub fn color(self, t: &crate::theme::Theme) -> ratatui::style::Color {
        match self {
            Self::Approval | Self::Question | Self::Connecting => t.warning,
            Self::Working => t.success,
            Self::Unread => t.accent_strong,
            Self::OutOfUsage | Self::Error => t.danger,
            Self::Idle => t.text_muted,
        }
    }
}

/// Compact short tag for an engine (matches Acrux's inspector/sidebar tags).
pub fn agent_short(kind: BackendKind) -> &'static str {
    match kind {
        BackendKind::Agy => "agy",
        BackendKind::Claude => "cld",
        BackendKind::Codex => "cdx",
        BackendKind::Kimi => "km",
        BackendKind::Local => "loc",
    }
}

/// Snapshot of one live session (current or parked) for rendering in Inspector, Sidebar, and Statusbar.
#[derive(Debug, Clone)]
pub struct ActiveSession {
    pub id: u64,
    pub session_id: Option<String>,
    pub title: String,
    pub backend: BackendKind,
    pub active: bool,
    pub status: SessionStatus,
}

impl ActiveSession {
    pub fn from_state(id: u64, s: &AppState, active: bool, unread: bool) -> Self {
        let title = s
            .session_title()
            .map(str::to_owned)
            .unwrap_or_else(|| s.workspace_short_name());
        Self {
            id,
            session_id: s.selected_session_id().map(str::to_owned),
            title,
            backend: s.backend,
            active,
            status: SessionStatus::from_state(s, unread),
        }
    }

    /// True if this active session matches a saved `SessionSummary` row.
    pub fn matches_summary(&self, summary: &SessionSummary) -> bool {
        summary.matches(self.backend, self.session_id.as_deref())
    }
}

/// Snapshot list for headless screenshot rendering (single state without a live pool).
pub fn snapshot_from_single(state: &AppState) -> Vec<ActiveSession> {
    vec![ActiveSession::from_state(1, state, true, false)]
}

/// Which interactive section of the Inspector currently has keyboard focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InspectorSection {
    #[default]
    Sessions,
    Tools,
}

/// Keyboard cursor state for Meissa's Inspector pane.
#[derive(Debug, Clone, Copy, Default)]
pub struct InspectorNav {
    pub section: InspectorSection,
    pub session_index: usize,
}

impl InspectorNav {
    pub fn toggle_section(&mut self) {
        self.section = match self.section {
            InspectorSection::Sessions => InspectorSection::Tools,
            InspectorSection::Tools => InspectorSection::Sessions,
        };
    }

    /// Align cursor when entering Inspector mode: focus Active Sessions when multiple sessions
    /// are alive (or there are no tools), landing on the active session row.
    pub fn enter(&mut self, sessions: &[ActiveSession], tool_count: usize) {
        if sessions.len() > 1 || tool_count == 0 {
            self.section = InspectorSection::Sessions;
            if let Some(pos) = sessions.iter().position(|s| s.active) {
                self.session_index = pos;
            }
        } else {
            self.section = InspectorSection::Tools;
        }
        self.clamp(sessions.len());
    }

    pub fn clamp(&mut self, session_count: usize) {
        if session_count == 0 {
            self.session_index = 0;
        } else {
            self.session_index = self.session_index.min(session_count - 1);
        }
    }
}

/// Per-session UI state preserved across session switches (drafts, scroll, undo, tool cursor).
#[derive(Clone)]
pub struct SessionLocal {
    pub stream_scroll: u16,
    pub stream_auto_follow: bool,
    pub inspector_tool_index: usize,
    pub input_lines: Vec<String>,
    pub cursor_row: usize,
    pub cursor_col: usize,
    pub autocomplete_idx: usize,
    pub undo_stack: Vec<(Vec<String>, usize, usize)>,
    pub redo_stack: Vec<(Vec<String>, usize, usize)>,
    pub history_idx: Option<usize>,
    pub history_draft: Option<String>,
}

impl Default for SessionLocal {
    fn default() -> Self {
        Self {
            stream_scroll: 0,
            stream_auto_follow: true,
            inspector_tool_index: 0,
            input_lines: vec![String::new()],
            cursor_row: 0,
            cursor_col: 0,
            autocomplete_idx: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            history_idx: None,
            history_draft: None,
        }
    }
}

impl SessionLocal {
    pub fn capture(state: &AppState) -> Self {
        Self {
            stream_scroll: state.stream_scroll,
            stream_auto_follow: state.stream_auto_follow,
            inspector_tool_index: state.inspector_tool_index,
            input_lines: state.input_lines.clone(),
            cursor_row: state.cursor_row,
            cursor_col: state.cursor_col,
            autocomplete_idx: state.autocomplete_idx,
            undo_stack: state.undo_stack.clone(),
            redo_stack: state.redo_stack.clone(),
            history_idx: state.history_idx,
            history_draft: state.history_draft.clone(),
        }
    }

    pub fn apply_to(&self, state: &mut AppState) {
        state.stream_scroll = self.stream_scroll;
        state.stream_auto_follow = self.stream_auto_follow;
        state.inspector_tool_index = self.inspector_tool_index;
        state.input_lines = self.input_lines.clone();
        state.cursor_row = self.cursor_row;
        state.cursor_col = self.cursor_col;
        state.autocomplete_idx = self.autocomplete_idx;
        state.undo_stack = self.undo_stack.clone();
        state.redo_stack = self.redo_stack.clone();
        state.history_idx = self.history_idx;
        state.history_draft = self.history_draft.clone();
    }

    pub fn has_draft(&self) -> bool {
        self.input_lines.iter().any(|l| !l.is_empty())
    }
}

/// One live engine session managed by Meissa (either currently shown or parked in the background).
pub struct SessionSlot {
    pub id: u64,
    pub handle: TabHandle,
    pub local: SessionLocal,
    pub prev: Arc<AppState>,
    pub seen_items: usize,
    pub unread: bool,
    pub watch: Watch,
}

impl SessionSlot {
    pub fn new(id: u64, handle: TabHandle, local: SessionLocal) -> Self {
        let prev = handle.state();
        let seen_items = prev.items.len();
        let mut watch = Watch::default();
        let _ = watch.changes(&prev);
        Self {
            id,
            handle,
            local,
            prev,
            seen_items,
            unread: false,
            watch,
        }
    }

    /// Whether displacing this session should keep it running in the background instead of
    /// shutting it down (same criteria as Acrux's `show_session`).
    pub fn should_park(&self) -> bool {
        let s = self.handle.state();
        s.is_working()
            || s.pending_permission.is_some()
            || !s.queued_prompts.is_empty()
            || s.remote_url.is_some()
            || s.connection == ConnectionState::Connecting
            || self.local.has_draft()
    }

    /// Whether this slot holds an idle, connected Agy ACP process that can be reused in place
    /// via `Cmd::NewSession` / `Cmd::LoadSession` instead of spawning a new process.
    pub fn can_reuse_idle_agy(&self, demo: bool) -> bool {
        if demo || self.local.has_draft() {
            return false;
        }
        let s = self.handle.state();
        !s.remote_peer
            && s.backend == BackendKind::Agy
            && s.connection == ConnectionState::Connected
            && !s.is_working()
            && s.pending_permission.is_none()
            && s.queued_prompts.is_empty()
            && s.remote_url.is_none()
    }

    pub fn matches_summary(&self, session: &SessionSummary) -> bool {
        let s = self.handle.state();
        !s.remote_peer && session.matches(s.backend, s.selected_session_id())
    }

    pub fn snapshot(&self, active: bool) -> ActiveSession {
        let s = self.handle.state();
        ActiveSession::from_state(self.id, &s, active, self.unread)
    }
}
