//! Meissa's icon on the home screen, drawn with `ratatui-image`: sixel, kitty or iTerm2 graphics
//! where the terminal has them, unicode half blocks elsewhere (and in screenshots).
//!
//! The renderers are plain functions of `AppState`, so the picker and the encoded image live in
//! a thread-local; each engine, background and size is encoded once.

use acrux::orbit::backend::BackendKind;
use image::DynamicImage;
use ratatui::Frame;
use ratatui::layout::{Rect, Size};
use ratatui::style::Color;

/// One icon per engine, in that engine's sky colours (dimmed). Rendered by
/// `cargo run --example icon -- --meissa` in the Acrux crate, with `assets/meissa.png`.
fn icon_png(backend: BackendKind) -> &'static [u8] {
    match backend {
        BackendKind::Agy => include_bytes!("../assets/meissa-agy.png"),
        BackendKind::Claude => include_bytes!("../assets/meissa-claude.png"),
        BackendKind::Codex => include_bytes!("../assets/meissa-codex.png"),
        BackendKind::Kimi => include_bytes!("../assets/meissa-kimi.png"),
        BackendKind::Local => include_bytes!("../assets/meissa-local.png"),
    }
}

/// How far the icon is mixed towards the panel behind it, so it sits quietly in the UI.
const BLEND: f32 = 0.3;

/// The icon's size in cells for a square of `rows` text rows (cells are about twice as tall as
/// they are wide, so it is `2 * rows` columns wide).
pub fn size_for(rows: u16) -> Size {
    Size::new(rows * 2, rows)
}

/// The engine's icon over `bg`, mixed [`BLEND`] of the way towards it.
fn prepared(backend: BackendKind, bg: (u8, u8, u8)) -> Option<DynamicImage> {
    let mut img = image::load_from_memory(icon_png(backend)).ok()?.into_rgba8();
    for px in img.pixels_mut() {
        let [r, g, b, a] = px.0;
        let k = (a as f32 / 255.0) * (1.0 - BLEND);
        let mix = |c: u8, d: u8| (c as f32 * k + d as f32 * (1.0 - k)).round() as u8;
        px.0 = [mix(r, bg.0), mix(g, bg.1), mix(b, bg.2), 255];
    }
    Some(DynamicImage::ImageRgba8(img))
}

/// Draws `backend`'s icon centred in `area`, which has the background `bg`; nothing when
/// [`init`] wasn't called.
pub fn draw(frame: &mut Frame, area: Rect, backend: BackendKind, bg: Color) {
    let bg = match bg {
        Color::Rgb(r, g, b) => (r, g, b),
        _ => (0, 0, 0),
    };
    imp::draw(frame, area, backend, bg);
}

pub use imp::init;

/// Sixel, kitty and iTerm2 graphics through `ratatui-image`.
#[cfg(not(target_os = "android"))]
mod imp {
    use std::cell::RefCell;

    use super::{BLEND, prepared};
    use acrux::orbit::backend::BackendKind;
    use ratatui::Frame;
    use ratatui::layout::{Rect, Size};
    use ratatui_image::picker::{Picker, ProtocolType};
    use ratatui_image::protocol::Protocol;
    use ratatui_image::{Image, Resize};

    /// What one encoded image was made for.
    #[derive(Clone, Copy, PartialEq)]
    struct Key {
        backend: BackendKind,
        bg: (u8, u8, u8),
        size: Size,
    }

    struct Icon {
        picker: Picker,
        /// Encoded images (the home screen's large icon and the sidebar's top-left logo, per engine
        /// and background), oldest first.
        cached: Vec<(Key, Protocol)>,
    }

    thread_local! {
        static ICON: RefCell<Option<Icon>> = const { RefCell::new(None) };
    }

    /// Pick the graphics protocol. Call once after entering the alternate screen and before reading
    /// terminal events (the query reads the terminal's reply from stdin). `MEISSA_IMAGES=halfblocks`
    /// (or `sixel`, `kitty`, `iterm2`) overrides the detection.
    pub fn init(query: bool) {
        let mut picker = if query { Picker::from_query_stdio().unwrap_or_else(|_| Picker::halfblocks()) } else { Picker::halfblocks() };
        if let Ok(name) = std::env::var("MEISSA_IMAGES") {
            let proto = match name.to_ascii_lowercase().as_str() {
                "sixel" => Some(ProtocolType::Sixel),
                "kitty" => Some(ProtocolType::Kitty),
                "iterm2" => Some(ProtocolType::Iterm2),
                "halfblocks" | "none" => Some(ProtocolType::Halfblocks),
                _ => None,
            };
            if let Some(p) = proto {
                picker.set_protocol_type(p);
            }
        }
        ICON.with(|icon| *icon.borrow_mut() = Some(Icon { picker, cached: Vec::new() }));
    }

    pub fn draw(frame: &mut Frame, area: Rect, backend: BackendKind, bg: (u8, u8, u8)) {
        ICON.with(|icon| {
            let mut icon = icon.borrow_mut();
            let Some(icon) = icon.as_mut() else { return };
            let key = Key { backend, bg, size: Size::new(area.width, area.height) };
            if !icon.cached.iter().any(|(k, _)| *k == key) {
                let Some(image) = prepared(backend, bg) else { return };
                let Ok(proto) = icon.picker.new_protocol(image, key.size, Resize::Fit(None)) else { return };
                if icon.cached.len() >= 4 {
                    icon.cached.remove(0);
                }
                icon.cached.push((key, proto));
            }
            if let Some((_, proto)) = icon.cached.iter().find(|(k, _)| *k == key) {
                let got = proto.size();
                let x = area.x + area.width.saturating_sub(got.width) / 2;
                let y = area.y + area.height.saturating_sub(got.height) / 2;
                frame.render_widget(Image::new(proto), Rect::new(x, y, got.width.min(area.width), got.height.min(area.height)));
            }
        });
    }
}

/// Unicode half blocks only: `ratatui-image` doesn't build on Android (its `rustix` has no
/// `shm` there), and Termux has no graphics protocols anyway.
#[cfg(target_os = "android")]
mod imp {
    use super::prepared;
    use acrux::orbit::backend::BackendKind;
    use image::imageops::FilterType;
    use ratatui::Frame;
    use ratatui::layout::Rect;
    use ratatui::style::Color;

    pub fn init(_query: bool) {}

    pub fn draw(frame: &mut Frame, area: Rect, backend: BackendKind, bg: (u8, u8, u8)) {
        // One cell is one pixel wide and two tall; the icon is square.
        let side = u32::from(area.width).min(u32::from(area.height) * 2);
        if side == 0 {
            return;
        }
        let Some(image) = prepared(backend, bg) else { return };
        let img = image.resize_exact(side, side, FilterType::Triangle).into_rgba8();
        let (cols, rows) = (side as u16, side.div_ceil(2) as u16);
        let (x0, y0) = (area.x + (area.width - cols) / 2, area.y + (area.height - rows.min(area.height)) / 2);
        let px = |x: u32, y: u32| if y < side { let p = img.get_pixel(x, y).0; Color::Rgb(p[0], p[1], p[2]) } else { Color::Rgb(bg.0, bg.1, bg.2) };
        let buf = frame.buffer_mut();
        for row in 0..rows {
            for col in 0..cols {
                if let Some(cell) = buf.cell_mut((x0 + col, y0 + row)) {
                    cell.set_char('\u{2580}').set_fg(px(col.into(), u32::from(row) * 2)).set_bg(px(col.into(), u32::from(row) * 2 + 1));
                }
            }
        }
    }
}
