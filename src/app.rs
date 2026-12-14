//! Multi-session Meissa controller: Acrux's engine (`acrux::orbit::core`) runs each live agent
//! session on tokio and publishes `AppState` snapshots; Meissa owns the active session plus any
//! parked background sessions, along with global UI fields (focus, overlays, theme) and per-session
//! UI fields (draft, scroll, undo/redo, tool cursor).
//!
//! Orbit Deck's renderers and key handlers read and write one `AppState`, so each frame
//! [`App::refresh`] builds a merged `view` (the active snapshot with global and per-session UI
//! fields overlaid), keys edit that view, and [`App::commit`] saves them back and broadcasts
//! config changes across every live session.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Instant;

use acrux::orbit::acp::SessionSummary;
use acrux::orbit::backend::{BackendKind, ResumeMode};
use acrux::orbit::config::AppConfig;
use acrux::orbit::core::{self, Cmd, Globals, TabHandle, TabSpec, caps_of};
use acrux::orbit::state::{AppState, FocusPane, PickerKind, PickerOption, SidebarSection};

use crate::links::Links;
use crate::sessions::{ActiveSession, InspectorNav, SessionLocal, SessionSlot, SessionTarget, find_session};
use crate::settings::SettingsSheet;

/// Copies Meissa's global (session-independent) UI fields between `AppState` values.
macro_rules! global_ui_fields {
    ($from:expr, $to:expr) => {
        global_ui_fields!(@copy $from, $to; theme, focus, show_sidebar, show_inspector,
            show_palette, sidebar_section, sidebar_index, palette_query, palette_idx,
            active_picker, picker_query, picker_idx, show_setup, setup_idx, show_keybinds,
            keybinds_scroll, show_settings, settings_idx, settings_editing, settings_edit_buf,
            should_quit)
    };
    (@copy $from:expr, $to:expr; $($f:ident),*) => {
        $( $to.$f = $from.$f.clone(); )*
    };
}

pub struct App {
    rt: tokio::runtime::Handle,
    demo: Option<String>,
    next_id: u64,
    active: SessionSlot,
    parked: Vec<SessionSlot>,
    pub globals: Globals,
    /// Global UI fields shared across sessions (the rest of this state is unused).
    local: AppState,
    /// What the UI draws and the keys edit (active session snapshot + UI fields).
    pub view: AppState,
    /// Live sessions (active + parked) in stable creation order for Inspector/Sidebar/Statusbar.
    pub active_sessions: Vec<ActiveSession>,
    /// Inspector section and session cursor.
    pub inspector_nav: InspectorNav,
    /// The Links sheet: sharing, saved peers and Claude Remote Control.
    pub links: Links,
    /// The Settings sheet: Acrux's tabbed settings adapted for Meissa.
    pub settings: SettingsSheet,
    /// A config Meissa changed and sent, shown until the active snapshot has it too.
    pending_config: Option<(AppConfig, String)>,
    /// Slash commands the engine itself knows (Acrux's UI commands are dropped from the list).
    native: HashSet<String>,
    started: Instant,
}

impl App {
    pub fn new(
        rt: tokio::runtime::Handle,
        demo: Option<String>,
        tab: TabHandle,
        globals: Globals,
        mut local: AppState,
        links: Links,
        settings: SettingsSheet,
    ) -> Self {
        let native = local.slash_commands.iter().map(|c| c.name.clone()).collect();
        let session_local = SessionLocal::capture(&local);
        let active = SessionSlot::new(1, tab, session_local);
        let view = (*active.prev).clone();
        local.theme = acrux::orbit::theme::Theme::load(local.config.theme_mode);
        let mut app = Self {
            rt,
            demo,
            next_id: 2,
            active,
            parked: Vec::new(),
            globals,
            view,
            local,
            active_sessions: Vec::new(),
            inspector_nav: InspectorNav::default(),
            links,
            settings,
            pending_config: None,
            native,
            started: Instant::now(),
        };
        app.refresh();
        app
    }

    pub fn send(&self, cmd: Cmd) {
        self.active.handle.send(cmd);
    }

    /// Shut down the active session and every parked background session.
    pub fn shutdown_all(&self) {
        self.active.handle.send(Cmd::Shutdown);
        for slot in &self.parked {
            slot.handle.send(Cmd::Shutdown);
        }
    }

    pub fn set_toast(&mut self, msg: impl Into<String>) {
        self.local.toast = Some((msg.into(), Instant::now()));
    }

    /// Breathing clock: one tick per 100 ms (`Theme::thinking_bar_colors`).
    fn tick(&self) -> u64 {
        (self.started.elapsed().as_millis() / 100) as u64
    }

    fn current_config(&self) -> AppConfig {
        self.pending_config
            .as_ref()
            .map(|(c, _)| c.clone())
            .unwrap_or_else(|| self.active.handle.state().config.clone())
    }

    fn spawn_slot(
        &mut self,
        spec: TabSpec,
        config: AppConfig,
        model_mode: Option<(String, String)>,
    ) -> SessionSlot {
        let id = self.next_id;
        self.next_id += 1;
        let handle = core::spawn_tab_with_model_mode(
            &self.rt,
            spec,
            config,
            self.globals.clone(),
            model_mode,
        );
        SessionSlot::new(id, handle, SessionLocal::default())
    }

    /// Replace the displayed session with `next`. If the displaced session has live work,
    /// an approval/question, queued prompts, remote sharing, or a draft, park it in the
    /// background; otherwise shut it down cleanly. Returns `true` when the previous session
    /// was parked.
    fn show_session(&mut self, next: SessionSlot) -> bool {
        let previous = std::mem::replace(&mut self.active, next);
        let parked = previous.should_park();
        if parked {
            self.parked.push(previous);
        } else {
            previous.handle.send(Cmd::Shutdown);
        }
        self.local.active_picker = None;
        self.local.show_palette = false;
        self.local.focus = FocusPane::Composer;
        parked
    }

    /// Start a new session (matching Acrux's `new_session`): keeps any running/draft session
    /// parked in the background instead of destroying it.
    pub fn new_session(&mut self) {
        let state = self.active.handle.state();
        if state.remote_peer {
            self.send(Cmd::NewPeerSession);
            self.local.focus = FocusPane::Composer;
            return;
        }
        let cfg = self.current_config();
        let mode = cfg
            .startup_mode_for(state.backend)
            .unwrap_or_else(|| state.current_mode.clone());
        if self.active.can_reuse_idle_agy(self.demo.is_some()) {
            self.active.local = SessionLocal::default();
            self.active.seen_items = 0;
            self.active.unread = false;
            self.active.handle.send(Cmd::NewSession {
                cwd: state.cwd.clone(),
                model: state.current_model.clone(),
                mode,
            });
            self.local.active_picker = None;
            self.local.show_palette = false;
            self.local.focus = FocusPane::Composer;
            self.set_toast("Started new session");
            return;
        }
        let spec = TabSpec {
            backend: state.backend,
            cwd: state.cwd.clone(),
            resume: ResumeMode::Fresh,
            demo: self.demo.as_ref().map(|_| "empty".to_owned()),
        };
        let slot = self.spawn_slot(spec, cfg, Some((state.current_model.clone(), mode)));
        let parked = self.show_session(slot);
        self.set_toast(if parked {
            "Started new session (previous kept in background)"
        } else {
            "Started new session"
        });
    }

    /// Open a saved session (matching Acrux's `open_session`): switches straight to an already
    /// live/parked session if open, otherwise spawns/loads it while parking any active work.
    pub fn open_session(&mut self, session: &SessionSummary) {
        let state = self.active.handle.state();
        if state.remote_peer {
            self.send(Cmd::Pick(
                PickerKind::Session,
                PickerOption {
                    id: session.key(),
                    label: session.title.clone(),
                    description: session.cwd.clone(),
                    active: false,
                    restricted: false,
                },
            ));
            self.local.focus = FocusPane::Composer;
            return;
        }
        if self.active.matches_summary(session) {
            self.local.active_picker = None;
            self.local.focus = FocusPane::Composer;
            return;
        }
        if let Some(idx) = self.parked.iter().position(|s| s.matches_summary(session)) {
            let slot = self.parked.remove(idx);
            self.show_session(slot);
            return;
        }
        if self.demo.is_none() && !state.agent_registry.is_installed(session.backend) {
            self.set_toast(format!("{} is unavailable", session.backend.label()));
            return;
        }
        let cwd = if Path::new(&session.cwd).is_dir() || self.demo.is_some() {
            session.cwd.clone()
        } else {
            state.cwd.clone()
        };
        if session.backend == BackendKind::Agy && self.active.can_reuse_idle_agy(self.demo.is_some()) {
            self.active.local = SessionLocal::default();
            self.active.seen_items = 0;
            self.active.unread = false;
            self.active.handle.send(Cmd::LoadSession { session: session.clone(), cwd });
            self.local.active_picker = None;
            self.local.focus = FocusPane::Composer;
            return;
        }
        let spec = TabSpec {
            backend: session.backend,
            cwd,
            resume: ResumeMode::ResumeId(session.id.clone()),
            demo: self.demo.clone(),
        };
        let cfg = self.current_config();
        let slot = self.spawn_slot(spec, cfg, None);
        let parked = self.show_session(slot);
        if parked {
            self.set_toast("Opened session (previous kept in background)");
        }
    }

    /// Handle `/resume <id>` without clobbering a running session.
    pub fn resume_by_id(&mut self, id: &str) {
        if let Some(found) = self
            .view
            .sessions
            .iter()
            .find(|s| s.id == id || s.id.starts_with(id))
            .cloned()
        {
            self.open_session(&found);
            return;
        }
        let state = self.active.handle.state();
        if state.remote_peer {
            self.send(Cmd::Submit(format!("/resume {id}")));
            return;
        }
        let spec = TabSpec {
            backend: state.backend,
            cwd: state.cwd.clone(),
            resume: ResumeMode::ResumeId(id.to_string()),
            demo: self.demo.clone(),
        };
        let cfg = self.current_config();
        let slot = self.spawn_slot(spec, cfg, None);
        let parked = self.show_session(slot);
        self.set_toast(format!(
            "Resuming {} session {id}{}",
            state.backend.label(),
            if parked { " (previous kept in background)" } else { "" }
        ));
    }

    /// Handle `/continue` without clobbering a running session.
    pub fn continue_session(&mut self) {
        let state = self.active.handle.state();
        if state.remote_peer || !self.active.should_park() {
            self.send(Cmd::Submit("/continue".into()));
            return;
        }
        let spec = TabSpec {
            backend: state.backend,
            cwd: state.cwd.clone(),
            resume: ResumeMode::ContinueLatest,
            demo: self.demo.clone(),
        };
        let cfg = self.current_config();
        let slot = self.spawn_slot(spec, cfg, None);
        self.show_session(slot);
        self.set_toast("Continuing latest session (previous kept in background)");
    }

    /// Switch to an open session (active or parked) by its stable slot ID.
    pub fn select_session(&mut self, id: u64) -> bool {
        if self.active.id == id {
            self.local.focus = FocusPane::Composer;
            return true;
        }
        if let Some(idx) = self.parked.iter().position(|s| s.id == id) {
            let slot = self.parked.remove(idx);
            self.show_session(slot);
            return true;
        }
        false
    }

    /// Handle `/session <n | title | id>`: switch to an open session or open a saved one.
    pub fn go_to_session(&mut self, query: &str) {
        match find_session(query, &self.active_sessions, &self.view.sessions) {
            SessionTarget::Live(id) if id == self.active.id => self.set_toast("Already in this session"),
            SessionTarget::Live(id) => {
                self.select_session(id);
            }
            SessionTarget::Saved(session) => self.open_session(&session),
            SessionTarget::ManyLive(positions) => {
                let list: Vec<String> = positions.iter().map(|n| format!("/session {n}")).collect();
                self.set_toast(format!("Several open sessions match: {}", list.join(", ")));
            }
            SessionTarget::ManySaved => {
                self.local.active_picker = Some(PickerKind::Session);
                self.local.picker_query = query.to_string();
                self.local.picker_idx = 0;
            }
            SessionTarget::NotFound => self.set_toast(format!("No session matches \"{query}\"")),
        }
    }

    /// Cycle through live sessions (`+1` next, `-1` previous) in stable order.
    pub fn cycle_session(&mut self, step: isize) {
        let len = self.active_sessions.len();
        if len <= 1 {
            return;
        }
        let cur = self.active_sessions.iter().position(|s| s.active).unwrap_or(0);
        let next = (cur as isize + step).rem_euclid(len as isize) as usize;
        let id = self.active_sessions[next].id;
        self.select_session(id);
    }

    /// Close a parked session, or close the active session when another live session exists.
    pub fn close_session(&mut self, id: u64) -> bool {
        if let Some(idx) = self.parked.iter().position(|s| s.id == id) {
            let slot = self.parked.remove(idx);
            slot.handle.send(Cmd::Shutdown);
            self.set_toast("Closed background session");
            return true;
        }
        if self.active.id == id && !self.parked.is_empty() {
            // Switch to the neighbour in stable ID order, then shut down the old active slot.
            let next_id = self
                .active_sessions
                .iter()
                .filter(|s| s.id != id)
                .map(|s| s.id)
                .next()
                .unwrap_or(self.parked[0].id);
            if let Some(idx) = self.parked.iter().position(|s| s.id == next_id) {
                let replacement = self.parked.remove(idx);
                let old = std::mem::replace(&mut self.active, replacement);
                old.handle.send(Cmd::Shutdown);
                self.set_toast("Closed session");
                return true;
            }
        }
        self.set_toast("Only one session open (Ctrl+Q to quit)");
        false
    }

    /// Dispatch a [`Cmd`] from `Keys`, parking the current session before switching backend or
    /// workspace when it holds running work, an approval, queued prompts, or a draft.
    pub fn handle_cmd(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Pick(PickerKind::Backend, ref opt)
                if !self.active.handle.state().remote_peer && self.active.should_park() =>
            {
                if let Some(target) = BackendKind::parse(&opt.id) {
                    self.switch_backend_preserving(target);
                    return;
                }
            }
            Cmd::Pick(PickerKind::Workspace, ref opt)
                if !self.active.handle.state().remote_peer && self.active.should_park() =>
            {
                self.switch_workspace_preserving(&opt.id);
                return;
            }
            Cmd::Sidebar(SidebarSection::Workspaces, idx)
                if !self.active.handle.state().remote_peer && self.active.should_park() =>
            {
                if let Some(ws) = self.view.workspaces.get(idx).cloned() {
                    self.switch_workspace_preserving(&ws);
                }
                return;
            }
            Cmd::Submit(ref line)
                if !self.active.handle.state().remote_peer
                    && self.active.should_park()
                    && self.try_handle_switching_slash(line) =>
            {
                return;
            }
            _ => {}
        }
        self.send(cmd);
    }

    fn try_handle_switching_slash(&mut self, line: &str) -> bool {
        let trimmed = line.trim();
        let mut parts = trimmed.split_whitespace();
        let Some(cmd) = parts.next() else { return false };
        let rest: Vec<&str> = parts.collect();
        match cmd {
            "/backend" => {
                if let Some(target) = rest.first().and_then(|s| BackendKind::parse(s)) {
                    self.switch_backend_preserving(target);
                    return true;
                }
            }
            "/agy" => {
                self.switch_backend_preserving(BackendKind::Agy);
                return true;
            }
            "/claude" => {
                self.switch_backend_preserving(BackendKind::Claude);
                return true;
            }
            "/codex" => {
                self.switch_backend_preserving(BackendKind::Codex);
                return true;
            }
            "/kimi" => {
                self.switch_backend_preserving(BackendKind::Kimi);
                return true;
            }
            "/local" => {
                self.switch_backend_preserving(BackendKind::Local);
                return true;
            }
            "/workspace" | "/cd" | "/add-workspace" if !rest.is_empty() => {
                self.switch_workspace_preserving(&rest.join(" "));
                return true;
            }
            _ => {}
        }
        false
    }

    fn switch_backend_preserving(&mut self, target: BackendKind) {
        let state = self.active.handle.state();
        if target == state.backend {
            return;
        }
        let mut cfg = self.current_config();
        cfg.backend = target;
        if self.demo.is_none() {
            cfg.save();
        }
        let spec = TabSpec {
            backend: target,
            cwd: state.cwd.clone(),
            resume: ResumeMode::Fresh,
            demo: self.demo.as_ref().map(|_| "empty".to_owned()),
        };
        let slot = self.spawn_slot(spec, cfg, None);
        let parked = self.show_session(slot);
        self.set_toast(format!(
            "Switched engine to {}{}",
            target.label(),
            if parked { " (previous kept in background)" } else { "" }
        ));
    }

    fn switch_workspace_preserving(&mut self, raw_path: &str) {
        let state = self.active.handle.state();
        let resolved = resolve_workspace_path(raw_path, &state.cwd);
        if self.demo.is_none() && !resolved.is_dir() {
            self.set_toast(format!("Folder not found: {}", resolved.display()));
            return;
        }
        let ws = resolved.to_string_lossy().to_string();
        let mut cfg = self.current_config();
        cfg.push_workspace(&ws);
        if self.demo.is_none() {
            cfg.save();
        }
        let spec = TabSpec {
            backend: state.backend,
            cwd: ws.clone(),
            resume: ResumeMode::Fresh,
            demo: self.demo.as_ref().map(|_| "empty".to_owned()),
        };
        let slot = self.spawn_slot(spec, cfg, None);
        let parked = self.show_session(slot);
        let short = Path::new(&ws)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or(ws);
        self.set_toast(format!(
            "Workspace: {short}{}",
            if parked { " (previous kept in background)" } else { "" }
        ));
    }

    /// Rebuilds `view` and `active_sessions` from live snapshots and Meissa's UI fields.
    pub fn refresh(&mut self) {
        if let Some(text) = self.links.poll() {
            self.set_toast(text);
        }

        // Poll background sessions: drop exited ones, track unread items, surface attention toasts.
        self.parked.retain(|slot| {
            if slot.handle.state().should_quit {
                slot.handle.send(Cmd::Shutdown);
                false
            } else {
                true
            }
        });
        let mut bg_toast: Option<String> = None;
        for slot in &mut self.parked {
            let snap = slot.handle.state();
            if snap.items.len() > slot.seen_items {
                slot.unread = true;
            }
            for ev in slot.watch.changes(&snap) {
                let title = snap
                    .session_title()
                    .map(str::to_owned)
                    .unwrap_or_else(|| snap.workspace_short_name());
                bg_toast = Some(format!("{title}: {} (Alt+])", ev.kind.label()));
            }
            slot.prev = snap;
        }
        if let Some(msg) = bg_toast {
            self.set_toast(msg);
        }

        // Poll active session and rebuild the merged view.
        let snap = self.active.handle.state();
        self.active.seen_items = snap.items.len();
        self.active.unread = false;
        let _ = self.active.watch.changes(&snap);
        self.adopt(&snap);

        let mut view = (*snap).clone();
        global_ui_fields!(self.local, view);
        self.active.local.apply_to(&mut view);
        // The newer toast wins (the engine's or one Meissa raised itself).
        if let Some((_, at)) = &self.local.toast
            && view.toast.as_ref().is_none_or(|(_, t)| t < at)
        {
            view.toast = self.local.toast.clone();
        }
        if let Some((config, _)) = &self.pending_config {
            if sig(&snap.config) == sig(config) {
                self.pending_config = None;
            } else {
                view.config = config.clone();
            }
        }
        // Acrux's own UI commands (tabs, editor, terminal, ...) have no meaning here,
        // except the four mode commands Meissa shares.
        view.slash_commands.retain(|c| {
            self.native.contains(&c.name)
                || crate::mode::Mode::from_slash(&format!("/{}", c.name)).is_some()
                || acrux::ui::commands::find(&format!("/{}", c.name)).is_none()
        });
        for (name, description) in [
            ("composer-mode", "Switch to Composer mode (Ctrl+L)"),
            ("conversation-mode", "Switch to Conversation mode (Ctrl+Shift+M)"),
            ("sidebar-mode", "Switch to Sidebar mode (Ctrl+B)"),
            ("inspector-mode", "Switch to Inspector mode (Ctrl+I)"),
            ("session", "Go to session by number, title or ID"),
            ("config-help", "Show meissa.toml path and all available config values"),
            ("reload-config", "Reload meissa.toml from disk"),
        ] {
            if !view.slash_commands.iter().any(|c| c.name == name) {
                view.slash_commands.push(acrux::orbit::acp::SlashCommandInfo {
                    name: name.to_owned(),
                    description: description.to_owned(),
                });
            }
        }
        // No hue animation: the linked-mode shift snaps to its target.
        view.link_hue_current = view.link_hue_target;
        view.tick = self.tick();
        self.links.mask(&mut view);
        self.view = view;
        self.active.prev = snap;

        // Rebuild Active Sessions list in stable creation order (never reorders on switch).
        let mut sessions = Vec::with_capacity(1 + self.parked.len());
        sessions.push(self.active.snapshot(true));
        sessions.extend(self.parked.iter().map(|s| s.snapshot(false)));
        sessions.sort_by_key(|s| s.id);
        self.active_sessions = sessions;
        self.inspector_nav.clamp(self.active_sessions.len());
    }

    /// Takes over what the engine opened or switched (slash commands like `/settings`, `/model`,
    /// `/theme`, `/quit`), then clears the engine's flags so it can raise them again.
    fn adopt(&mut self, snap: &AppState) {
        // The sheet never opens by itself (a key meant for the composer must not let a device in).
        if let Some(code) = &snap.remote_pair_code
            && self.active.prev.remote_pair_code.as_ref() != Some(code)
            && !self.links.open
        {
            self.set_toast(format!("A device wants to pair. Code {code}: Ctrl+Y to answer"));
        }
        let prev = &self.active.prev;
        let mut dismiss = false;
        macro_rules! rising {
            ($($f:ident),*) => {$(
                if snap.$f && !prev.$f {
                    self.local.$f = true;
                    dismiss = true;
                }
            )*};
        }
        rising!(show_settings, show_keybinds, show_setup, show_palette);
        if snap.show_settings && !prev.show_settings {
            self.local.settings_editing = false;
            self.settings.open(None);
        }
        if snap.active_picker.is_some() && snap.active_picker != prev.active_picker {
            self.local.active_picker = snap.active_picker;
            self.local.picker_query = snap.picker_query.clone();
            self.local.picker_idx = snap.picker_idx;
            self.send(Cmd::ClosePicker);
        }
        if snap.should_quit {
            self.local.should_quit = true;
        }
        if snap.show_sidebar != prev.show_sidebar {
            self.local.show_sidebar = snap.show_sidebar;
        }
        if snap.show_inspector != prev.show_inspector {
            self.local.show_inspector = snap.show_inspector;
        }
        if snap.theme.mode != prev.theme.mode {
            self.local.theme = snap.theme.clone();
        }
        if dismiss {
            self.send(Cmd::DismissOverlays);
        }
    }

    /// Keeps what the keys changed in `view`: global UI fields stay on `local`, per-session UI
    /// fields stay on `active.local`, a new toast is Meissa's, and a changed config goes to every
    /// live session (and the usage scanner's budgets).
    pub fn commit(&mut self) {
        global_ui_fields!(self.view, self.local);
        self.active.local = SessionLocal::capture(&self.view);
        if self.view.toast.as_ref().map(|t| t.1) != self.active.prev.toast.as_ref().map(|t| t.1) {
            self.local.toast = self.view.toast.clone();
        }
        let shown = self
            .pending_config
            .as_ref()
            .map(|(c, _)| c)
            .unwrap_or(&self.active.prev.config);
        let now = sig(&self.view.config);
        if now != sig(shown) {
            let _ = self.globals.caps.send(caps_of(&self.view.config));
            self.active.handle.send(Cmd::Config(Box::new(self.view.config.clone())));
            for slot in &self.parked {
                slot.handle.send(Cmd::Config(Box::new(self.view.config.clone())));
            }
            self.pending_config = Some((self.view.config.clone(), now));
        }
    }
}

fn resolve_workspace_path(raw_path: &str, cwd: &str) -> PathBuf {
    let expanded = if let Some(rest) = raw_path.strip_prefix('~') {
        if let Some(home) = dirs::home_dir() {
            let trimmed = rest.trim_start_matches(['/', '\\']);
            home.join(trimmed).to_string_lossy().to_string()
        } else {
            raw_path.to_string()
        }
    } else {
        raw_path.to_string()
    };
    let p = PathBuf::from(&expanded);
    if p.is_absolute() {
        p
    } else {
        Path::new(cwd).join(p)
    }
}

/// A comparable fingerprint of a config (it has no `PartialEq`).
fn sig(config: &AppConfig) -> String {
    serde_json::to_string(config).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn test_app(rt: &tokio::runtime::Runtime, scenario: &str) -> App {
        let config = AppConfig::default();
        let repaint: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
        let globals = core::demo_globals(&config, repaint);
        let spec = TabSpec {
            backend: BackendKind::Claude,
            cwd: "workspace".to_string(),
            resume: ResumeMode::Fresh,
            demo: Some(scenario.to_string()),
        };
        let tab = core::spawn_tab(rt.handle(), spec, config.clone(), globals.clone());
        let local = AppState::new("workspace".to_string(), config);
        App::new(
            rt.handle().clone(),
            Some(scenario.to_string()),
            tab,
            globals,
            local,
            Links::new(true),
            SettingsSheet::new(true),
        )
    }

    #[test]
    fn new_session_parks_draft_and_keeps_active_order_stable() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let mut app = test_app(&rt, "empty");

        // Give the first session a draft so creating a new session parks it instead of closing it.
        let first_id = app.active_sessions[0].id;
        app.view.input_lines = vec!["draft in first".to_string()];
        app.commit();

        app.new_session();
        app.refresh();
        assert_eq!(app.active_sessions.len(), 2);
        let second_id = app.active_sessions.iter().find(|s| s.active).unwrap().id;
        assert_ne!(first_id, second_id);
        assert_eq!(app.view.input_lines, vec![String::new()]);

        // Give the second session a draft too so switching back parks it as well.
        app.view.input_lines = vec!["draft in second".to_string()];
        app.commit();

        let order_before: Vec<u64> = app.active_sessions.iter().map(|s| s.id).collect();
        assert!(app.select_session(first_id));
        app.refresh();
        assert_eq!(app.view.input_lines, vec!["draft in first".to_string()]);
        let order_after: Vec<u64> = app.active_sessions.iter().map(|s| s.id).collect();
        assert_eq!(order_before, order_after);

        // Switching back restores the second session's draft and keeps stable order.
        app.cycle_session(1);
        app.refresh();
        assert_eq!(app.view.input_lines, vec!["draft in second".to_string()]);
        assert_eq!(app.active_sessions.iter().find(|s| s.active).unwrap().id, second_id);

        // Closing the parked first session leaves only the second.
        assert!(app.close_session(first_id));
        app.refresh();
        assert_eq!(app.active_sessions.len(), 1);
        assert_eq!(app.active_sessions[0].id, second_id);

        app.shutdown_all();
    }

    #[test]
    fn switching_from_streaming_session_parks_working_tab() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let mut app = test_app(&rt, "streaming");
        let first_id = app.active_sessions[0].id;
        assert!(app.view.is_working());

        // Switching to a new session while working must NOT block or discard the working session.
        app.new_session();
        app.refresh();
        assert_eq!(app.active_sessions.len(), 2);
        let parked = app.active_sessions.iter().find(|s| s.id == first_id).unwrap();
        assert!(!parked.active);
        assert_eq!(parked.status, crate::sessions::SessionStatus::Working);

        // Switching backend while the new session has a draft parks both without error.
        app.view.input_lines = vec!["draft".to_string()];
        app.commit();
        app.handle_cmd(Cmd::Pick(
            PickerKind::Backend,
            PickerOption {
                id: "codex".to_string(),
                label: "Codex".to_string(),
                description: String::new(),
                active: false,
                restricted: false,
            },
        ));
        app.refresh();
        assert_eq!(app.active_sessions.len(), 3);
        assert_eq!(app.view.backend, BackendKind::Codex);

        app.shutdown_all();
    }
}
