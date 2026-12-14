//! What the showcase sits on: colour fields and large type, moving, for the
//! glass above them to bend, and the frost a translucent window lays over it.

use gpui::{
    App, Corners, Div, GlassEffect, IntoElement, ParentElement as _, RenderOnce, Styled as _,
    Window, canvas, div, hsla, linear_color_stop, linear_gradient, prelude::FluentBuilder as _, px,
};
use theme::{Appearance, TextStyle, Theme, Typeset as _};

const FIELDS: [Field; 5] = [
    Field::new(0.62, 520.0, (180.0, 160.0), (140.0, 90.0), 0.21),
    Field::new(0.93, 440.0, (760.0, 140.0), (120.0, 110.0), 0.17),
    Field::new(0.08, 380.0, (560.0, 560.0), (170.0, 70.0), 0.25),
    Field::new(0.47, 360.0, (120.0, 600.0), (90.0, 120.0), 0.19),
    Field::new(0.78, 300.0, (880.0, 520.0), (110.0, 80.0), 0.23),
];
/// The words that pass beneath, one per row.
const WORDS: [&str; 3] = ["SwiftUI-lean", "Liquid Glass", "gpui"];

/// A disc of colour that wanders around a centre.
struct Field {
    hue: f32,
    diameter: f32,
    centre: (f32, f32),
    /// How far it strays from the centre on each axis.
    wander: (f32, f32),
    /// Turns a second.
    speed: f32,
}

impl Field {
    const fn new(
        hue: f32,
        diameter: f32,
        centre: (f32, f32),
        wander: (f32, f32),
        speed: f32,
    ) -> Self {
        Self {
            hue,
            diameter,
            centre,
            wander,
            speed,
        }
    }

    /// The field `seconds` in, at `lightness`.
    fn paint(&self, seconds: f32, lightness: f32) -> Div {
        let phase = seconds * self.speed * std::f32::consts::TAU;
        let size = self.diameter;
        div()
            .absolute()
            .left(px(self.centre.0 + self.wander.0 * phase.sin() - size / 2.0))
            .top(px(
                self.centre.1 + self.wander.1 * (phase * 1.3).cos() - size / 2.0
            ))
            .size(px(size))
            .rounded_full()
            .bg(linear_gradient(
                135.0,
                linear_color_stop(hsla(self.hue, 0.85, lightness, 1.0), 0.0),
                linear_color_stop(hsla((self.hue + 0.08) % 1.0, 0.85, lightness, 1.0), 1.0),
            ))
    }
}

/// The wallpaper `seconds` into the tour.
#[derive(IntoElement)]
pub struct Wallpaper {
    pub seconds: f32,
    /// Seen through a translucent window, under a [`Frost`].
    pub behind_window: bool,
}

impl RenderOnce for Wallpaper {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let dark = matches!(theme.appearance, Appearance::Dark);
        let (top, bottom, lightness, ink) = match dark {
            true => (
                hsla(0.66, 0.45, 0.10, 1.0),
                hsla(0.75, 0.40, 0.16, 1.0),
                0.55,
                0.10,
            ),
            false => (
                hsla(0.58, 0.60, 0.92, 1.0),
                hsla(0.85, 0.50, 0.90, 1.0),
                0.62,
                0.08,
            ),
        };
        let t = self.seconds;
        let word = |(row, text): (usize, &'static str)| {
            let drift = (t * 40.0 * if row % 2 == 0 { 1.0 } else { -1.0 }) % 1400.0;
            div()
                .absolute()
                .top(px(40.0 + row as f32 * 230.0))
                .left(px(drift - 200.0 * row as f32))
                .whitespace_nowrap()
                .text_style(TextStyle::LargeTitle)
                .text_size(px(150.0))
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(hsla(0.0, 0.0, if dark { 1.0 } else { 0.0 }, ink))
                .child(text)
        };
        div()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .bg(linear_gradient(
                160.0,
                linear_color_stop(top, 0.0),
                linear_color_stop(bottom, 1.0),
            ))
            .children(FIELDS.iter().map(|field| field.paint(t, lightness)))
            .children(WORDS.into_iter().enumerate().map(word))
            .when(self.behind_window, |wallpaper| {
                wallpaper.child(Frost { corner: 0.0 })
            })
    }
}

/// The window server's blur of what is behind a translucent window, over the
/// element's bounds: the theme's `window_blur`, with no lens, rim or tint.
/// Absolute, filling its parent; painted before what is to sit on it.
#[derive(IntoElement)]
pub struct Frost {
    /// The radius of its corners.
    pub corner: f32,
}

impl RenderOnce for Frost {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let blur = Theme::of(cx).window_blur;
        let corner = self.corner;
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                window.paint_backdrop_blur(
                    bounds,
                    Corners::all(px(corner)),
                    GlassEffect {
                        blur_radius: px(blur),
                        lens: px(0.0),
                        reach: px(0.0),
                        magnify: 0.0,
                        dispersion: 0.0,
                        gain: 1.0,
                        saturation: 1.0,
                        tint: gpui::transparent_black(),
                        edge: 0.0,
                        edge_width: px(0.0),
                        edge_aa: px(0.0),
                    },
                );
            },
        )
        .absolute()
        .inset_0()
    }
}
