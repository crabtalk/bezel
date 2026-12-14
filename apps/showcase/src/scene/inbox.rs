//! A mail client.

use crate::{
    Showcase,
    scene::{TOP, content_card, sidebar, sidebar_heading},
};
use gpui::{
    AnyElement, Context, IntoElement as _, ParentElement as _, Styled as _, div,
    prelude::FluentBuilder as _, px,
};
use icons::{Icon, glyph};
use motion::{Fade, Painter};
use theme::{Selection, TextStyle, Theme, Typeset as _};
use ui::{
    control_bar::{self, Shape},
    stack,
    widgets::{ButtonStyle, Buttons as _, Content as _, Layout as _},
};

const MAILBOXES: [(&[u8], &str, Option<&str>); 5] = [
    (glyph::Inbox, "Inbox", Some("12")),
    (glyph::Star, "Starred", None),
    (glyph::Send, "Sent", None),
    (glyph::Archive, "Archive", None),
    (glyph::Trash, "Trash", None),
];
const LABELS: [(&[u8], &str); 3] = [
    (glyph::Tag, "Design"),
    (glyph::Tag, "Releases"),
    (glyph::Tag, "Travel"),
];
/// Sender, subject, first line, time, unread.
const MESSAGES: [(&str, &str, &str, &str, bool); 6] = [
    (
        "Mira Okafor",
        "Glass review, round two",
        "The toolbar reads much better over the photo now. One note on the rim…",
        "9:41",
        true,
    ),
    (
        "Release bot",
        "bezel 0.3.0 published",
        "Fifteen crates went out to crates.io. The changelog is attached.",
        "9:12",
        true,
    ),
    (
        "Jonas Weber",
        "Table virtualisation",
        "Scrolling 100k rows holds 120 fps on the M2. Numbers inside.",
        "Yesterday",
        false,
    ),
    (
        "Aiko Tanaka",
        "Trip to Lisbon",
        "Flights are booked. Do you want the window seat this time?",
        "Yesterday",
        false,
    ),
    (
        "Sam Rivera",
        "Dark mode tokens",
        "I moved the greys onto the brand tint, so the whole palette follows.",
        "Mon",
        false,
    ),
    (
        "Priya Nair",
        "Editor: tables in markdown",
        "Pasting from a spreadsheet now lands as a GFM table.",
        "Sun",
        false,
    ),
];

pub(super) fn render(theme: &Theme, cx: &mut Context<Showcase>) -> AnyElement {
    let painter = Painter::of(cx);
    let nav = |index: usize, icon: &'static [u8], label: &'static str| {
        theme.nav_row(
            Some(Icon::glyph(icon)),
            label,
            Selection::new(index == 0, true),
            Fade::new(painter, format!("inbox-nav-{index}")),
        )
    };
    let rows = div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .children(
            MAILBOXES
                .iter()
                .enumerate()
                .map(|(index, (icon, label, count))| {
                    nav(index, icon, label).when_some(*count, |row, count| {
                        row.child(
                            div()
                                .text_style(TextStyle::Subheadline)
                                .text_color(theme.text_faint)
                                .child(count),
                        )
                    })
                }),
        )
        .child(sidebar_heading(theme, "Labels"))
        .children(
            LABELS
                .iter()
                .enumerate()
                .map(|(index, (icon, label))| nav(index + MAILBOXES.len(), icon, label)),
        );
    let list = div()
        .w(px(320.0))
        .h_full()
        .flex()
        .flex_col()
        .border_r_1()
        .border_color(theme.border)
        .child(
            stack::row()
                .px(px(16.0))
                .pt(px(TOP - 20.0))
                .pb(px(10.0))
                .justify_between()
                .child(div().text_style(TextStyle::Title2).child("Inbox"))
                .child(theme.badge_active("12 unread")),
        )
        .children(MESSAGES.iter().enumerate().map(
            |(index, (from, subject, first, time, unread))| {
                let selected = index == 0;
                div()
                    .mx(px(8.0))
                    .px(px(10.0))
                    .py(px(9.0))
                    .rounded(px(Theme::control_radius()))
                    .when(selected, |row| row.bg(theme.accent.opacity(0.18)))
                    .flex()
                    .gap(px(10.0))
                    .child(theme.avatar(initials(from)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                stack::row()
                                    .justify_between()
                                    .child(
                                        stack::row()
                                            .gap(px(6.0))
                                            .when(*unread, |row| {
                                                row.child(ui::widgets::status_dot(theme.accent))
                                            })
                                            .child(
                                                div()
                                                    .text_style(TextStyle::Headline)
                                                    .text_color(theme.text)
                                                    .child(*from),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_style(TextStyle::Caption)
                                            .text_color(theme.text_faint)
                                            .child(*time),
                                    ),
                            )
                            .child(
                                div()
                                    .text_style(TextStyle::Subheadline)
                                    .text_color(theme.text)
                                    .child(*subject),
                            )
                            .child(
                                div()
                                    .text_style(TextStyle::Subheadline)
                                    .text_color(theme.text_muted)
                                    .truncate()
                                    .child(*first),
                            ),
                    )
            },
        ));
    let (from, subject, ..) = MESSAGES[0];
    let reading = div()
        .relative()
        .flex_1()
        .min_w_0()
        .h_full()
        .px(px(28.0))
        .pt(px(TOP - 20.0))
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(div().text_style(TextStyle::Title).child(subject))
        .child(
            stack::row()
                .gap(px(10.0))
                .child(theme.avatar(initials(from)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(div().text_style(TextStyle::Headline).child(from))
                        .child(
                            div()
                                .text_style(TextStyle::Subheadline)
                                .text_color(theme.text_muted)
                                .child("to the design team · 9:41"),
                        ),
                ),
        )
        .child(
            div()
                .text_style(TextStyle::Body)
                .text_color(theme.text)
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child("The toolbar reads much better over the photo now. The rim catches the light the way the system's does, and the blur keeps the text behind it legible.")
                .child("One note: the selected row in the sidebar could use a touch more contrast in light mode. Otherwise this is ready to ship.")
                .child(
                    stack::row()
                        .gap(px(8.0))
                        .child(theme.badge("Design"))
                        .child(theme.badge("Liquid Glass")),
                ),
        )
        .child(
            stack::row()
                .gap(px(8.0))
                .child(theme.button("Reply", ButtonStyle::Prominent, None))
                .child(theme.button("Forward", ButtonStyle::Secondary, None)),
        )
        .child(
            div()
                .absolute()
                .bottom(px(70.0))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(control_bar::control_bar(
                    "inbox-actions",
                    Shape::Pill,
                    |theme, _, _| {
                        let glyph = |icon: &'static [u8]| {
                            control_bar::bar_button(icon, 30.0, theme.text_muted).into_any_element()
                        };
                        (
                            vec![glyph(glyph::Reply), glyph(glyph::Forward)],
                            None,
                            vec![glyph(glyph::Archive), glyph(glyph::Trash), glyph(glyph::Flag)],
                        )
                    },
                )),
        );
    div()
        .absolute()
        .inset_0()
        .child(sidebar("inbox-sidebar", rows))
        .child(content_card(theme, div().flex().child(list).child(reading)))
        .into_any_element()
}

/// The first letter of each of a name's first two words.
fn initials(name: &str) -> String {
    name.split_whitespace()
        .take(2)
        .filter_map(|word| word.chars().next())
        .collect()
}
