//! The bundled, original icon font is independent of installed system fonts.
use iced::{widget, Font};

pub const BYTES: &[u8] = include_bytes!("../assets/click-play-icons.ttf");

#[derive(Clone, Copy)]
pub enum Icon {
    Pencil,
    Folder,
    Settings,
    Left,
    Right,
    Refresh,
    Selected,
    Unselected,
    Minus,
    Plus,
    Account,
}

pub fn text(icon: Icon, size: u16) -> widget::Text<'static> {
    let glyph = match icon {
        Icon::Pencil => "\u{E000}",
        Icon::Folder => "\u{E001}",
        Icon::Settings => "\u{E002}",
        Icon::Left => "\u{E003}",
        Icon::Right => "\u{E004}",
        Icon::Refresh => "\u{E005}",
        Icon::Selected => "\u{E006}",
        Icon::Unselected => "\u{E007}",
        Icon::Minus => "\u{E008}",
        Icon::Plus => "\u{E009}",
        Icon::Account => "\u{E00A}",
    };
    widget::text(glyph)
        .font(Font::with_name("Click Play Icons"))
        .size(size)
}
