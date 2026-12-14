//! A music player: every panel is glass, over the wallpaper moving beneath.

use crate::scene::{INSET, TOP, sidebar_heading};
use gpui::{
    AnyElement, IntoElement as _, ParentElement as _, Styled as _, div, hsla, linear_color_stop,
    linear_gradient, px,
};
use icons::glyph;
use theme::{Glass, SurfaceStyle, TextStyle, Theme, Typeset as _};
use ui::{
    control_bar::{self, Shape},
    stack, surface,
    widgets::{Content as _, Controls as _},
};

/// Title, artist, length.
const QUEUE: [(&str, &str, &str); 5] = [
    ("Refraction", "The Lensing Hours", "3:41"),
    ("Soft Rim", "Mono Bloom", "4:05"),
    ("Index of Air", "Caldera", "2:58"),
    ("Specular", "Nightglass", "3:22"),
    ("Low Tide Blur", "Arc Lamp", "5:10"),
];
/// The playing track's length, in seconds.
const LENGTH: f32 = 221.0;
/// Where the playing track was when the tour began.
const START: f32 = 64.0;

pub(super) fn render(seconds: f32, theme: &Theme) -> AnyElement {
    let played = START + seconds % (LENGTH - START);
    let (title, artist, _) = QUEUE[0];
    let glass = |id: &'static str, build: gpui::Div| {
        surface::of(id, SurfaceStyle::Glass(Glass::Regular), move |_, _, _| {
            build
        })
    };
    let clock = |at: f32| format!("{}:{:02}", at as u32 / 60, at as u32 % 60);
    let now_playing = glass(
        "player-now",
        div()
            .w(px(380.0))
            .p(px(20.0))
            .rounded(px(Theme::panel_radius() * 2.0))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(
                div()
                    .size(px(340.0))
                    .rounded(px(Theme::panel_radius() * 1.5))
                    .bg(linear_gradient(
                        135.0,
                        linear_color_stop(hsla(0.93, 0.8, 0.6, 1.0), 0.0),
                        linear_color_stop(hsla(0.6, 0.8, 0.45, 1.0), 1.0),
                    ))
                    .flex()
                    .items_end()
                    .p(px(18.0))
                    .child(
                        div()
                            .text_style(TextStyle::LargeTitle)
                            .text_color(hsla(0.0, 0.0, 1.0, 0.9))
                            .child("Lensing"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(div().text_style(TextStyle::Title2).child(title))
                    .child(
                        div()
                            .text_style(TextStyle::Body)
                            .text_color(theme.text_muted)
                            .child(artist),
                    ),
            )
            .child(theme.progress_bar(played / LENGTH))
            .child(
                stack::row()
                    .justify_between()
                    .text_style(TextStyle::Caption)
                    .text_color(theme.text_faint)
                    .child(clock(played))
                    .child(format!("-{}", clock(LENGTH - played))),
            ),
    );
    let transport = control_bar::control_bar("player-transport", Shape::Pill, |theme, _, _| {
        let button = |icon: &'static [u8]| {
            control_bar::bar_button(icon, 30.0, theme.text_muted).into_any_element()
        };
        (
            vec![
                button(glyph::Shuffle),
                button(glyph::SkipBack),
                button(glyph::Pause),
                button(glyph::SkipForward),
                button(glyph::Repeat),
            ],
            None,
            vec![button(glyph::Volume2)],
        )
    });
    let queue = glass(
        "player-queue",
        div()
            .w(px(260.0))
            .pb(px(10.0))
            .rounded(px(Theme::panel_radius() * 2.0))
            .flex()
            .flex_col()
            .child(sidebar_heading(theme, "Up next"))
            .children(QUEUE.iter().skip(1).map(|(title, artist, length)| {
                stack::row()
                    .px(px(14.0))
                    .py(px(8.0))
                    .gap(px(10.0))
                    .child(theme.avatar(&title[..1]))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .child(div().text_style(TextStyle::Headline).child(*title))
                            .child(
                                div()
                                    .text_style(TextStyle::Subheadline)
                                    .text_color(theme.text_muted)
                                    .child(*artist),
                            ),
                    )
                    .child(
                        div()
                            .text_style(TextStyle::Caption)
                            .text_color(theme.text_faint)
                            .child(*length),
                    )
            })),
    );
    let level = 0.5 + 0.35 * (seconds * 1.7).sin().abs();
    let meter = glass(
        "player-level",
        div()
            .w(px(260.0))
            .p(px(14.0))
            .rounded(px(Theme::panel_radius() * 2.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(div().text_style(TextStyle::Headline).child("Volume"))
            .child(theme.slider(level)),
    );
    div()
        .absolute()
        .inset_0()
        .pt(px(TOP))
        .px(px(INSET * 4.0))
        .text_color(theme.text)
        .flex()
        .justify_center()
        .gap(px(28.0))
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(16.0))
                .child(now_playing)
                .child(transport),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(16.0))
                .child(queue)
                .child(meter),
        )
        .into_any_element()
}
