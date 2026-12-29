use iced::{
    widget::{button, container},
    Background, Border, Color, Font, Gradient, Radians, Shadow, Theme, Vector,
};
pub const WHITE: Color = Color::from_rgb(0.94, 0.95, 0.98);
pub const MUTED: Color = Color::from_rgb(0.65, 0.68, 0.75);
pub const SURFACE: Color = Color::from_rgb(0.12, 0.14, 0.18);
pub const ERROR: Color = Color::from_rgb(1.0, 0.56, 0.56);
pub const SUCCESS: Color = Color::from_rgb(0.46, 0.86, 0.66);
pub fn bold() -> Font {
    Font {
        weight: iced::font::Weight::Bold,
        ..Font::DEFAULT
    }
}
fn blend(c: Color, other: Color, t: f32) -> Color {
    super::mix(c, other, t)
}
fn rounded(radius: f32, color: Color, width: f32) -> Border {
    Border {
        radius: radius.into(),
        color,
        width,
    }
}
fn gradient(a: Color, b: Color) -> Background {
    Background::Gradient(Gradient::Linear(
        iced::gradient::Linear::new(Radians(0.75))
            .add_stop(0.0, a)
            .add_stop(1.0, b),
    ))
}
pub fn background(accent: Color, alpha: f32) -> container::Style {
    let base = Color::from_rgb(0.047, 0.052, 0.075);
    container::Style {
        background: Some(gradient(base, blend(base, accent, 0.13 + 0.05 * alpha))),
        text_color: Some(WHITE),
        ..Default::default()
    }
}
pub fn panel(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Color::from_rgba(0.1, 0.12, 0.16, 0.9).into()),
        border: rounded(20.0, Color::from_rgba(1.0, 1.0, 1.0, 0.08), 1.0),
        ..Default::default()
    }
}
fn button_base(background: Option<Background>, color: Color, border: Border) -> button::Style {
    button::Style {
        background,
        text_color: color,
        border,
        shadow: Shadow::default(),
    }
}
pub fn play(accent: Color, status: button::Status) -> button::Style {
    let dark = Color::from_rgb(0.10, 0.13, 0.19);
    let muted = status == button::Status::Disabled;
    let light = match status {
        button::Status::Hovered => blend(accent, Color::WHITE, 0.16),
        button::Status::Pressed => blend(accent, dark, 0.25),
        button::Status::Disabled => blend(accent, dark, 0.7),
        _ => accent,
    };
    let text = if muted {
        MUTED
    } else if light.r * 0.2126 + light.g * 0.7152 + light.b * 0.0722 > 0.62 {
        Color::from_rgb(0.08, 0.09, 0.13)
    } else {
        WHITE
    };
    button::Style {
        background: Some(gradient(light, blend(light, dark, 0.18))),
        text_color: text,
        border: rounded(16.0, Color::TRANSPARENT, 0.0),
        shadow: Shadow {
            color: Color::from_rgba(
                accent.r,
                accent.g,
                accent.b,
                if status == button::Status::Hovered {
                    0.28
                } else {
                    0.09
                },
            ),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 13.0,
        },
    }
}
pub fn primary(accent: Color, status: button::Status) -> button::Style {
    let mut s = play(accent, status);
    s.border.radius = 9.0.into();
    s.shadow = Shadow::default();
    s
}
pub fn ghost(_: &Theme, status: button::Status) -> button::Style {
    let color = match status {
        button::Status::Hovered | button::Status::Pressed => {
            Some(Color::from_rgba(1.0, 1.0, 1.0, 0.09).into())
        }
        _ => None,
    };
    button_base(
        color,
        if status == button::Status::Disabled {
            MUTED
        } else {
            WHITE
        },
        rounded(8.0, Color::TRANSPARENT, 0.0),
    )
}
pub fn list(_: &Theme, status: button::Status) -> button::Style {
    let c = if matches!(status, button::Status::Hovered | button::Status::Pressed) {
        Color::from_rgb(0.20, 0.23, 0.29)
    } else {
        SURFACE
    };
    button_base(
        Some(c.into()),
        if status == button::Status::Disabled {
            MUTED
        } else {
            WHITE
        },
        rounded(9.0, Color::TRANSPARENT, 0.0),
    )
}
pub fn quick(hover: f32, status: button::Status) -> button::Style {
    let active = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button_base(
        Some(
            Color::from_rgba(
                1.0,
                1.0,
                1.0,
                if active { 0.17 } else { 0.025 + 0.06 * hover },
            )
            .into(),
        ),
        Color::from_rgba(
            WHITE.r,
            WHITE.g,
            WHITE.b,
            if active { 1.0 } else { 0.42 + 0.58 * hover },
        ),
        rounded(7.0, Color::TRANSPARENT, 0.0),
    )
}
pub fn swatch(c: Color, status: button::Status) -> button::Style {
    button_base(
        Some(c.into()),
        WHITE,
        rounded(
            7.0,
            if status == button::Status::Hovered {
                WHITE
            } else {
                Color::TRANSPARENT
            },
            2.0,
        ),
    )
}
