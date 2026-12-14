use crate::sessions::{ActiveSession, SessionStatus};
use crate::theme::{blend, rgb_color, Theme};
use crate::ui::mode_tone;
use crate::state::{truncate_ellipsis, AppState, ConnectionState};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

pub fn render(frame: &mut Frame, area: Rect, state: &AppState, sessions: &[ActiveSession]) {
    let themed = crate::theme::of(state);
    let t = &themed;
    let conn_color = match state.connection {
        ConnectionState::Connected => t.success,
        ConnectionState::Connecting | ConnectionState::Reconnecting => t.warning,
        ConnectionState::Error => t.danger,
        ConnectionState::Demo => t.info,
    };

    let seg = |text: String, fg: ratatui::style::Color, pair: (ratatui::style::Color, ratatui::style::Color)| -> Vec<Span<'static>> {
        let label = format!(" {text} ");
        let n = label.chars().count();
        let a = Theme::color_to_rgb(pair.0, (0, 0, 0));
        let b = Theme::color_to_rgb(pair.1, a);
        label
            .chars()
            .enumerate()
            .map(|(i, ch)| {
                let tt = if n <= 1 { 0.0 } else { i as f32 / (n - 1) as f32 };
                Span::styled(
                    ch.to_string(),
                    Style::default().fg(fg).bg(rgb_color(blend(a, b, tt))).add_modifier(Modifier::BOLD),
                )
            })
            .collect()
    };
    let (conn_text, conn_fg) = if let Some(loc_st) = &state.local_status {
        (format!("{} {}", crate::ui::BUSY, loc_st), t.warning)
    } else if state.turn_active {
        let detail = truncate_ellipsis(&state.live_activity_detail(), 42);
        (format!("{} {detail}", crate::ui::BUSY), t.info)
    } else {
        (
            format!("{} {}", state.connection.symbol(), state.connection.label()),
            conn_color,
        )
    };
    let mode_col = mode_tone(&state.current_mode, t);

    let engine_label = format!(" {} ", state.backend.label());
    let n_eng = engine_label.chars().count();
    let mut left_spans = vec![Span::raw(" ")];
    for (i, ch) in engine_label.chars().enumerate() {
        let tt = if n_eng <= 1 { 0.0 } else { i as f32 / (n_eng - 1) as f32 };
        let a = Theme::color_to_rgb(t.accent, (0, 0, 0));
        let b = Theme::color_to_rgb(t.accent_end, a);
        left_spans.push(Span::styled(
            ch.to_string(),
            Style::default()
                .fg(t.text_on_accent)
                .bg(rgb_color(blend(a, b, tt)))
                .add_modifier(Modifier::BOLD),
        ));
    }
    left_spans.push(Span::raw(" "));
    left_spans.extend(seg(conn_text, conn_fg, t.tint_pair(conn_fg)));
    left_spans.push(Span::raw(" "));
    left_spans.extend(seg(state.current_mode_name().to_string(), mode_col, t.tint_pair(mode_col)));
    let bg_count = sessions.iter().filter(|s| !s.active).count();
    if bg_count > 0 {
        let bg_wait = sessions.iter().filter(|s| !s.active && s.status.needs_attention()).count();
        let bg_work = sessions.iter().filter(|s| !s.active && s.status == SessionStatus::Working).count();
        let bg_unread = sessions.iter().filter(|s| !s.active && s.status == SessionStatus::Unread).count();
        let (label, col) = if bg_wait > 0 {
            (format!("! {bg_wait} waiting"), t.warning)
        } else if bg_work > 0 {
            (format!("{} {bg_work} bg", crate::ui::BUSY), t.success)
        } else if bg_unread > 0 {
            (format!("● {bg_unread} unread"), t.accent_strong)
        } else {
            (format!("+{bg_count} bg"), t.text_muted)
        };
        left_spans.push(Span::raw(" "));
        left_spans.extend(seg(label, col, t.tint_pair(col)));
    }
    left_spans.push(Span::raw("  "));
    left_spans.extend(vec![
        Span::styled(
            state.workspace_short_name(),
            Style::default().fg(t.text).add_modifier(Modifier::BOLD),
        ),
        Span::styled("  ·  ", Style::default().fg(t.border_strong)),
        Span::styled(
            state.current_model_name().to_string(),
            Style::default().fg(t.text_secondary),
        ),
    ]);

    let right_text = if let Some(toast) = state.active_toast() {
        format!("{toast} ")
    } else if state.turn_active {
        "Esc cancel · Ctrl+O mode · Ctrl+P palette ".to_string()
    } else if area.width >= 140 {
        "Ctrl+O mode · Ctrl+P palette · F1 keys · Ctrl+G engine · Ctrl+U setup · Ctrl+T theme ".to_string()
    } else {
        "Ctrl+O mode · Ctrl+P palette · F1 keys · Ctrl+T theme ".to_string()
    };

    let left_len: usize = left_spans.iter().map(|s| s.content.chars().count()).sum();
    let total_w = area.width as usize;

    let mut spans = left_spans;
    if total_w > left_len + 8 {
        let avail = total_w - left_len;
        let clipped_right = truncate_ellipsis(&right_text, avail.saturating_sub(2));
        let gap = total_w.saturating_sub(left_len + clipped_right.chars().count());
        spans.push(Span::raw(" ".repeat(gap)));
        let right_color = if state.active_toast().is_some() {
            t.accent_strong
        } else {
            t.text_muted
        };
        spans.push(Span::styled(clipped_right, Style::default().fg(right_color)));
    }

    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::default().bg(t.surface).fg(t.text)),
        area,
    );
}
