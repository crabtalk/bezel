//! The showcase's own screens: what an app built on bezel ships, drawn whole
//! from its components over the [`Wallpaper`].

use crate::{
    Showcase,
    wallpaper::{Frost, Wallpaper},
};
use gpui::{AnyElement, Context, Div, IntoElement as _, ParentElement as _, Styled as _, div, px};
use theme::{Glass, SurfaceStyle, TextStyle, Theme, Typeset as _};
use ui::surface;

mod inbox;
mod player;
mod settings;

/// Where a scene's content starts below the top edge, clear of the window's
/// traffic lights.
const TOP: f32 = 44.0;
/// The gap between the frame's edge and a floating panel.
const INSET: f32 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    /// A mail client: a sidebar, a message list and a reading pane.
    Inbox,
    /// Preferences in grouped rows, showing the brand they are set to.
    Settings,
    /// A music player's controls over the moving wallpaper.
    Player,
}

impl Scene {
    /// The scene `seconds` into the tour.
    pub fn render(self, seconds: f32, theme: &Theme, cx: &mut Context<Showcase>) -> AnyElement {
        let body = match self {
            Self::Inbox => inbox::render(theme, cx),
            Self::Settings => settings::render(theme, cx),
            Self::Player => player::render(seconds, theme),
        };
        div()
            .absolute()
            .inset_0()
            .child(Wallpaper {
                seconds,
                behind_window: false,
            })
            .child(body)
            .into_any_element()
    }
}

/// A sidebar of glass down the left edge, under the traffic lights.
fn sidebar(id: &'static str, rows: Div) -> AnyElement {
    div()
        .absolute()
        .top(px(INSET))
        .bottom(px(INSET))
        .left(px(INSET))
        .w(px(210.0))
        .child(surface::of(
            id,
            SurfaceStyle::Glass(Glass::Regular),
            move |_, _, _| {
                div()
                    .size_full()
                    .rounded(px(Theme::panel_radius()))
                    .pt(px(TOP))
                    .px(px(8.0))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(rows)
            },
        ))
        .into_any_element()
}

/// The small heading over a run of sidebar rows.
fn sidebar_heading(theme: &Theme, title: &'static str) -> Div {
    div()
        .px(px(8.0))
        .pt(px(12.0))
        .pb(px(4.0))
        .text_style(TextStyle::Caption)
        .text_color(theme.text_faint)
        .child(title)
}

/// The content card right of the sidebar: the theme's content fill over the
/// frost, as a window with vibrancy lays it over what is behind the window.
fn content_card(theme: &Theme, content: Div) -> AnyElement {
    let corner = Theme::panel_radius();
    div()
        .absolute()
        .top(px(INSET))
        .bottom(px(INSET))
        .left(px(230.0))
        .right(px(INSET))
        .child(Frost { corner })
        .child(
            content
                .size_full()
                .rounded(px(corner))
                .overflow_hidden()
                .bg(theme.content_bg())
                .text_color(theme.text),
        )
        .into_any_element()
}
