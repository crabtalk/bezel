//! Preferences, in grouped rows. Every control shows the brand and appearance
//! the app is set to, so the tour's sweeps are seen moving them.

use crate::{
    Showcase,
    scene::{TOP, content_card, sidebar, sidebar_heading},
};
use gpui::{AnyElement, Context, IntoElement as _, ParentElement as _, Styled as _, div, hsla, px};
use icons::{Icon, glyph};
use motion::{Fade, Painter};
use theme::{AppExt as _, Appearance, Selection, TextStyle, Theme, Typeset as _};
use ui::{
    stack,
    widgets::{ButtonStyle, Buttons as _, Controls as _, Layout as _, Scaffolding as _},
};

const PANES: [(&[u8], &str); 6] = [
    (glyph::Palette, "Appearance"),
    (glyph::Bell, "Notifications"),
    (glyph::Monitor, "Displays"),
    (glyph::Keyboard, "Keyboard"),
    (glyph::Lock, "Privacy"),
    (glyph::User, "Account"),
];
/// The swatches beside the accent's own.
const OTHER_HUES: [f32; 5] = [0.0, 0.08, 0.33, 0.55, 0.8];
/// The corner radius the slider's far end stands for.
const RADIUS_MAX: f32 = 16.0;

pub(super) fn render(theme: &Theme, cx: &mut Context<Showcase>) -> AnyElement {
    let painter = Painter::of(cx);
    let brand = cx.brand();
    let dark = matches!(theme.appearance, Appearance::Dark);
    let rows = div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(sidebar_heading(theme, "Settings"))
        .children(PANES.iter().enumerate().map(|(index, (icon, label))| {
            theme.nav_row(
                Some(Icon::glyph(icon)),
                *label,
                Selection::new(index == 0, true),
                Fade::new(painter, format!("settings-nav-{index}")),
            )
        }));
    let row = |first: bool, icon: &'static [u8], title: &'static str| {
        theme
            .card_row(first)
            .child(theme.row_icon(icon))
            .child(theme.row_title(title))
    };
    let segments = |labels: [&'static str; 3], on: usize| {
        theme.toggle_group().children(
            labels
                .into_iter()
                .enumerate()
                .map(|(index, label)| theme.toggle_group_item(label, index == on)),
        )
    };
    // The brand's accent, picked, then other hues around the wheel.
    let picked = div()
        .size(px(20.0))
        .rounded_full()
        .bg(theme.accent)
        .border_2()
        .border_color(theme.text);
    let swatches = std::iter::once(picked).chain(OTHER_HUES.into_iter().map(|hue| {
        div()
            .size(px(20.0))
            .rounded_full()
            .bg(hsla(hue, 0.7, 0.55, 1.0))
    }));
    let group = |title: &'static str| {
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(theme.field_label(title))
    };
    let body = div()
        .w(px(560.0))
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(div().text_style(TextStyle::Title).child("Appearance"))
        .child(
            group("Theme").child(
                theme
                    .group_box()
                    .child(row(true, glyph::SunMoon, "Appearance").child(segments(
                        ["Light", "Dark", "Auto"],
                        if dark { 1 } else { 0 },
                    )))
                    .child(
                        row(false, glyph::Palette, "Accent colour")
                            .child(stack::row().gap(px(8.0)).children(swatches)),
                    )
                    .child(
                        row(false, glyph::Square, "Corner radius").child(
                            div()
                                .w(px(180.0))
                                .child(theme.slider((brand.radius / RADIUS_MAX).clamp(0.0, 1.0))),
                        ),
                    ),
            ),
        )
        .child(
            group("Windows").child(
                theme
                    .group_box()
                    .child(
                        row(true, glyph::Layers, "Liquid Glass").child(theme.toggle(brand.glass)),
                    )
                    .child(row(false, glyph::PanelLeft, "Show sidebar").child(theme.toggle(true)))
                    .child(
                        row(false, glyph::AppWindow, "Reduce motion").child(theme.toggle(false)),
                    ),
            ),
        )
        .child(
            stack::row()
                .gap(px(8.0))
                .justify_end()
                .child(theme.button("Restore defaults", ButtonStyle::Secondary, None))
                .child(theme.button("Done", ButtonStyle::Prominent, None)),
        );
    div()
        .absolute()
        .inset_0()
        .child(sidebar("settings-sidebar", rows))
        .child(content_card(
            theme,
            div().pt(px(TOP)).flex().justify_center().child(body),
        ))
        .into_any_element()
}
