use crate::sessions::{ActiveSession, SessionStatus};
use crate::ui::section_header;
use crate::state::{truncate_ellipsis, AppState, FocusPane, SidebarSection};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::symbols::merge::MergeStrategy;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Padding, Paragraph};
use ratatui::Frame;
use std::path::Path;

pub fn render(frame: &mut Frame, area: Rect, state: &AppState, active_sessions: &[ActiveSession]) {
    let themed = crate::theme::of(state);
    let t = &themed;
    let focused = state.focus == FocusPane::Sidebar;
    let border_color = if focused { t.accent } else { t.border };

    // Single right hairline divider — zero 4-sided box clutter, merged cleanly with touching edges
    let block = Block::default()
        .borders(Borders::RIGHT)
        .merge_borders(MergeStrategy::Exact)
        .border_style(Style::default().fg(border_color))
        .padding(Padding::new(2, 1, 1, 1))
        .style(Style::default().bg(t.surface).fg(t.text));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let max_w = inner.width as usize;
    let mut lines: Vec<Line<'static>> = Vec::new();

    // App logo (top-left, replacing the ◎ symbol) + wordmark (engine gradient) + theme mode
    let icon = crate::icon::size_for(2);
    let show_icon = inner.width >= icon.width + 8 && inner.height >= 8;
    if show_icon {
        let indent = " ".repeat((icon.width + 1) as usize);
        let mut row0 = vec![Span::raw(indent.clone())];
        row0.extend(t.gradient_spans("Meissa", true, None));
        let row1 = vec![
            Span::raw(indent),
            Span::styled(
                truncate_ellipsis(t.mode.label(), max_w.saturating_sub(icon.width as usize + 1)),
                Style::default().fg(t.text_muted),
            ),
        ];
        lines.push(Line::from(row0));
        lines.push(Line::from(row1));
        lines.push(Line::from(""));
    } else {
        let mut wm = t.gradient_spans("Meissa", true, None);
        wm.push(Span::styled(
            format!("  {}", t.mode.label()),
            Style::default().fg(t.text_muted),
        ));
        lines.push(Line::from(wm));
        lines.push(Line::from(""));
    }

    // Section 1: Workspaces
    lines.push(section_header(
        "◧",
        "Workspaces",
        None,
        t.info,
        focused && state.sidebar_section == SidebarSection::Workspaces,
        t,
    ));
    for (i, ws) in state.workspaces.iter().take(4).enumerate() {
        let name = Path::new(ws)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| ws.clone());
        let active = ws.eq_ignore_ascii_case(&state.cwd);
        let selected =
            focused && state.sidebar_section == SidebarSection::Workspaces && state.sidebar_index == i;
        lines.push(sidebar_row(&name, active, selected, max_w, t));
    }
    lines.push(Line::from(""));

    // Section 2: Sessions (gets priority over Commands for vertical room)
    let ws_rows = state.workspaces.len().min(4);
    let hdr_rows = if show_icon { 3 } else { 2 };
    let base = hdr_rows + (1 + ws_rows + 1) + 2 + 5 + 1;
    let avail = (inner.height as usize).saturating_sub(base);
    let sess_cap = avail.saturating_sub(3).clamp(4, 10);
    let sess_focused = focused && state.sidebar_section == SidebarSection::Sessions;
    let total_sess = state.sessions.len();
    let sess_count = if sess_focused && total_sess > sess_cap {
        format!("{}/{total_sess}", state.sidebar_index.min(total_sess - 1) + 1)
    } else {
        total_sess.to_string()
    };
    lines.push(section_header(
        "≡",
        "Sessions",
        Some(sess_count),
        t.blue,
        sess_focused,
        t,
    ));
    if state.sessions.is_empty() {
        lines.push(Line::from(Span::styled(
            "  No saved sessions",
            Style::default().fg(t.text_muted),
        )));
    } else {
        let sel = state.sidebar_index.min(total_sess - 1);
        let start = if sess_focused && sel >= sess_cap {
            (sel + 1 - sess_cap).min(total_sess.saturating_sub(sess_cap))
        } else {
            0
        };
        for (off, sess) in state.sessions.iter().skip(start).take(sess_cap).enumerate() {
            let i = start + off;
            let active = sess.matches(state.backend, state.selected_session_id());
            let selected = sess_focused && state.sidebar_index == i;
            let live_badge = active_sessions
                .iter()
                .find(|live| live.matches_summary(sess))
                .and_then(|live| match live.status {
                    SessionStatus::Idle => None,
                    st => Some((st.glyph(), st.color(t))),
                });
            lines.push(sidebar_session_row(&sess.title, active, selected, live_badge, max_w, t));
        }
    }
    lines.push(Line::from(""));

    // Section 3: Backend, Model & mode
    lines.push(section_header(
        "◆",
        "Agent",
        None,
        t.accent,
        focused
            && matches!(
                state.sidebar_section,
                SidebarSection::Backend | SidebarSection::Models | SidebarSection::Modes
            ),
        t,
    ));
    lines.push(Line::from(vec![
        Span::styled("  Engine ", Style::default().fg(t.text_muted)),
        Span::styled(
            state.backend.label().to_string(),
            Style::default()
                .fg(t.accent_strong)
                .add_modifier(Modifier::BOLD),
        ),
    ]));
    lines.push(Line::from(vec![
        Span::styled("  Model  ", Style::default().fg(t.text_muted)),
        Span::styled(
            truncate_ellipsis(state.current_model_name(), max_w.saturating_sub(9)),
            Style::default().fg(t.text).add_modifier(Modifier::BOLD),
        ),
    ]));
    lines.push(Line::from(vec![
        Span::styled("  Mode   ", Style::default().fg(t.text_muted)),
        Span::styled(
            state.current_mode_name().to_string(),
            Style::default().fg(t.text_secondary),
        ),
        Span::styled(" · ", Style::default().fg(t.text_muted)),
        Span::styled(
            state.current_effort().to_string(),
            Style::default().fg(t.text_secondary),
        ),
    ]));
    lines.push(Line::from(""));

    // Section 4: Quick slash commands (scrollable via Sidebar keys or mouse wheel over sidebar)
    let cmd_section = state.sidebar_section == SidebarSection::Commands;
    let cmd_focused = focused && cmd_section;
    let total_cmds = state.slash_commands.len();
    let max_cmds = (inner.height as usize).saturating_sub(lines.len() + 1).max(3);
    let cmd_sel = if cmd_section {
        state.sidebar_index.min(total_cmds.saturating_sub(1))
    } else {
        0
    };
    let cmd_start = if cmd_section && cmd_sel >= max_cmds {
        (cmd_sel + 1 - max_cmds).min(total_cmds.saturating_sub(max_cmds))
    } else {
        0
    };

    let cmd_count = if total_cmds > max_cmds {
        let arrow = match (cmd_start > 0, cmd_start + max_cmds < total_cmds) {
            (true, true) => " ↑↓",
            (true, false) => " ↑",
            (false, true) => " ↓",
            (false, false) => "",
        };
        if cmd_section && (cmd_focused || cmd_start > 0) {
            format!("{}/{total_cmds}{arrow}", cmd_sel + 1)
        } else {
            format!("{total_cmds}{arrow}")
        }
    } else {
        total_cmds.to_string()
    };
    lines.push(section_header("/", "Commands", Some(cmd_count), t.purple, cmd_focused, t));
    for (offset, cmd) in state
        .slash_commands
        .iter()
        .skip(cmd_start)
        .take(max_cmds)
        .enumerate()
    {
        let abs_idx = cmd_start + offset;
        let selected = cmd_focused && cmd_sel == abs_idx;
        let row_bg = if selected { t.surface_active } else { t.surface };
        let marker = if selected { "▌ " } else { "  " };
        let label = format!("/{}", cmd.name);
        let desc_max = max_w.saturating_sub(label.len() + 4);
        let desc = truncate_ellipsis(&cmd.description, desc_max);
        let pad = max_w.saturating_sub(2 + label.len() + 1 + desc.chars().count());
        lines.push(Line::from(vec![
            Span::styled(marker, Style::default().fg(t.accent).bg(row_bg)),
            Span::styled(
                label,
                Style::default()
                    .fg(t.accent_strong)
                    .bg(row_bg)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" ", Style::default().bg(row_bg)),
            Span::styled(desc, Style::default().fg(t.text_muted).bg(row_bg)),
            Span::styled(" ".repeat(pad), Style::default().bg(row_bg)),
        ]));
    }

    frame.render_widget(Paragraph::new(lines).style(Style::default().bg(t.surface)), inner);
    if show_icon {
        crate::icon::draw(
            frame,
            Rect::new(inner.x, inner.y, icon.width, icon.height),
            state.backend,
            t.surface,
        );
    }
}

fn sidebar_row(
    label: &str,
    active: bool,
    selected: bool,
    max_w: usize,
    t: &crate::theme::Theme,
) -> Line<'static> {
    let row_bg = if selected { t.surface_active } else { t.surface };
    let marker = if active || selected { "▌ " } else { "  " };
    let marker_color = if active || selected { t.accent } else { t.surface };
    let text_color = if active || selected { t.text } else { t.text_secondary };
    let text_mod = if active { Modifier::BOLD } else { Modifier::empty() };

    let shown = truncate_ellipsis(label, max_w.saturating_sub(3));
    let pad = max_w.saturating_sub(shown.chars().count() + 2);

    let text_style = |bg| Style::default().fg(text_color).bg(bg).add_modifier(text_mod);
    let cells: Vec<char> = format!("{shown}{}", " ".repeat(pad)).chars().collect();
    let total = cells.len() + 2;
    let mut spans = vec![Span::styled(
        marker,
        Style::default().fg(marker_color).bg(if selected { t.row_bg_at(0, total) } else { row_bg }),
    )];
    if selected {
        for (i, ch) in cells.iter().enumerate() {
            spans.push(Span::styled(ch.to_string(), text_style(t.row_bg_at(i + 2, total))));
        }
    } else {
        spans.push(Span::styled(shown, text_style(row_bg)));
        spans.push(Span::styled(" ".repeat(pad), Style::default().bg(row_bg)));
    }
    Line::from(spans)
}

fn sidebar_session_row(
    label: &str,
    active: bool,
    selected: bool,
    badge: Option<(&'static str, ratatui::style::Color)>,
    max_w: usize,
    t: &crate::theme::Theme,
) -> Line<'static> {
    let Some((glyph, badge_col)) = badge else {
        return sidebar_row(label, active, selected, max_w, t);
    };
    let row_bg = if selected { t.surface_active } else { t.surface };
    let marker = if active || selected { "▌ " } else { "  " };
    let marker_color = if active || selected { t.accent } else { t.surface };
    let text_color = if active || selected { t.text } else { t.text_secondary };
    let text_mod = if active { Modifier::BOLD } else { Modifier::empty() };

    let badge_w = glyph.chars().count() + 1;
    let shown = truncate_ellipsis(label, max_w.saturating_sub(3 + badge_w));
    let pad = max_w.saturating_sub(2 + shown.chars().count() + badge_w);
    let total = 2 + shown.chars().count() + pad + badge_w;
    let bg_at = |col: usize| if selected { t.row_bg_at(col, total) } else { row_bg };
    let text_style = |bg| Style::default().fg(text_color).bg(bg).add_modifier(text_mod);

    let mut spans = vec![Span::styled(
        marker,
        Style::default().fg(marker_color).bg(bg_at(0)),
    )];
    if selected {
        let cells: Vec<char> = format!("{shown}{}", " ".repeat(pad)).chars().collect();
        for (i, ch) in cells.iter().enumerate() {
            spans.push(Span::styled(ch.to_string(), text_style(bg_at(i + 2))));
        }
    } else {
        spans.push(Span::styled(shown, text_style(row_bg)));
        spans.push(Span::styled(" ".repeat(pad), Style::default().bg(row_bg)));
    }
    spans.push(Span::styled(
        format!(" {glyph}"),
        Style::default()
            .fg(badge_col)
            .bg(bg_at(total.saturating_sub(badge_w)))
            .add_modifier(Modifier::BOLD),
    ));
    Line::from(spans)
}
