//! Rows, headings, key hints and dialog primitives.

use super::*;
use crate::widgets::{Button, ButtonStyle, Buttons};
use gpui::{App, ClickEvent, RenderOnce, ScrollHandle, Window};

/// A dialog's edge to its content, and between its body and its buttons:
/// 20pt, an `NSAlert`'s (macOS 26.6, 2026-12-21).
const DIALOG_PAD: f32 = 20.0;
/// Between a dialog's title and its body: an `NSAlert`'s message to its
/// informative text, 10pt (macOS 26.6, 2026-12-21).
const DIALOG_TITLE_GAP: f32 = 10.0;

/// One menu row (the reference `menuItem`): `gap-2.5 rounded-lg px-2 py-1.5`,
/// active = `bg-white/10 text-foreground`. The caller adds the id/click
/// listener.
///
/// `active` is the row the cursor is on, and a menu has exactly one cursor.
/// `Some(fade)` lets the mouse light a row by itself, animated over
/// `transition-colors` (floating-styles.ts), for a menu holding no cursor of
/// its own; its key must be stable across frames (the id string is a good
/// choice). `None` is for a menu that owns an active index and moves it from
/// `on_mouse_move` — move, not hover: gpui settles hover at paint time, so a
/// list that re-filters or scrolls under a still mouse would drag the cursor
/// to wherever the pointer sits.
pub fn menu_row(theme: &Theme, active: bool, fade: Option<Fade>) -> gpui::Div {
    let row = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .px(px(MENU_ROW_INSET))
        .py(px(MENU_ROW_PAD_Y))
        // Concentric with the card it sits in rather than a radius of its own:
        // 12 − 4 = 8, which is where the crate's most-repeated corner value
        // came from all along.
        .rounded(px(Theme::inset_radius(Theme::surface_radius(), MENU_PAD)))
        .text_style(TextStyle::Body)
        .cursor_pointer();
    match (active, fade) {
        (true, _) => row
            .bg(theme.card_selected_bg())
            .shadow(theme::glass_selected_shadows())
            .text_color(theme.text),
        (false, None) => row.text_color(theme.text.opacity(0.9)),
        (false, Some(fade)) => {
            let mut row = row
                .text_color(motion::hover_blend(
                    &fade,
                    theme.text.opacity(0.9),
                    theme.text,
                ))
                .bg(motion::hover_blend(
                    &fade,
                    theme::ink(0.0),
                    theme.element_hover,
                ));
            // Imperative form — the caller's `.id(...)` makes the element stateful
            // (hover listeners need element state, `.on_hover` needs `Stateful`).
            row.interactivity().on_hover(motion::hover_listener(fade));
            row
        }
    }
}

/// A section heading inside a floating menu, as `NSMenuItem.sectionHeader`
/// sets one: 11pt semibold, in the secondary tone, as tall as an item (macOS
/// 26.6, 2026-12-21).
pub fn menu_heading(theme: &Theme, label: impl Into<SharedString>) -> gpui::Div {
    let pad = (menu_row_height() - TextStyle::Subheadline.painted_line_height()) / 2.0;
    div()
        .px(px(MENU_ROW_INSET))
        .py(px(pad))
        .text_style(TextStyle::Subheadline)
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(theme.text_muted)
        .child(label.into())
}

/// A line of plain text in a menu — see [`crate::menu::Item::Note`].
pub fn menu_note(theme: &Theme, text: impl Into<SharedString>) -> gpui::Div {
    div()
        .px(px(8.0))
        .py(px(2.0))
        .text_style(TextStyle::Caption)
        .text_color(theme.text_muted)
        .child(text.into())
}

/// Hairline divider between menu sections, across the card's full width. An
/// `NSMenu` separator takes 11pt (macOS 26.6, 2026-12-21).
pub fn divider(theme: &Theme) -> gpui::Div {
    div()
        .h(px(1.0))
        .mx(px(-MENU_PAD))
        .my(px(5.0))
        .bg(theme.border_faint)
}

/// The recessed band tone for a palette/picker header or footer strip — a
/// translucent black so the glass still reads through (the add-space palette
/// converged on this; measured subtler tones vanish against the dim scrim).
/// Free function (like [`ink`]/[`hairline`]/[`wash`]), mirroring
/// [`Theme::band`], for the several callers with no `Theme`/`cx` in scope
/// (some outside this crate's `ui` module tree — threading a `&Theme` param
/// would ripple past this task's file scope).
pub fn band() -> gpui::Hsla {
    theme::band()
}

/// One footer key-cap (22px, rounded-5, `white/[0.05]`) holding arbitrary
/// children — the base of [`key_hint_text`] and the search-bar chips ("⌘K",
/// "esc").
pub fn key_cap(_theme: &Theme) -> gpui::Div {
    div()
        .h(px(22.0))
        .px(px(5.0))
        .rounded(px(5.0))
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(4.0))
        .bg(ink(0.05))
}

/// The tiny verb after a key-cap.
pub(super) fn key_hint_label(theme: &Theme, label: &'static str) -> gpui::Div {
    div()
        .text_style(TextStyle::Caption)
        .text_color(theme.text_muted.opacity(0.45))
        .child(SharedString::from(label))
}

/// A footer legend whose cap holds a WORD ("tab", "esc") instead of a glyph
/// — for keys with no icon in the set.
pub fn key_hint_text(
    theme: &Theme,
    cap: impl Into<SharedString>,
    label: &'static str,
) -> gpui::Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(5.0))
        .child(
            key_cap(theme)
                .text_style(TextStyle::Subheadline)
                .font_family(theme.font_mono.clone())
                .text_color(theme.text_muted.opacity(0.7))
                .child(cap.into()),
        )
        .child(key_hint_label(theme, label))
}

/// A muted kbd hint chip inside menu rows (`⌘↵`-style accelerators).
pub fn kbd_hint(theme: &Theme, label: impl Into<SharedString>) -> gpui::Div {
    div()
        .flex_none()
        .px(px(5.0))
        .py(px(1.0))
        .rounded(px(5.0))
        .bg(ink(0.05))
        .text_style(TextStyle::Caption)
        .font_family(theme.font_mono.clone())
        .text_color(theme.text_muted.opacity(0.6))
        .child(label.into())
}

/// The query line at the top of a picker popover: a magnifier, the field, and
/// a hairline under it.
///
/// The field belongs in `with_frame(false)` — a box here would be a second
/// frame inside the card's. Full-bleed like [`divider`], and the glyph sits on
/// the row labels' own inset so the line reads as the head of the list rather
/// than a control dropped on top of it.
pub fn search_line(theme: &Theme, input: AnyElement) -> gpui::Div {
    stack::row()
        .mx(px(-MENU_PAD))
        .px(px(MENU_PAD + MENU_ROW_INSET))
        .py(px(7.0))
        .mb(px(MENU_PAD))
        .border_b_1()
        .border_color(theme.border_faint)
        .text_style(TextStyle::Body)
        .child(
            icons::icon(icons::glyph::Search)
                .size(px(13.0))
                .text_color(theme.text_faint),
        )
        .child(div().flex_1().child(input))
}

// ---------------------------------------------------------------------------
// Dialog primitives (the reference dialog.tsx / sidebar dialogs.tsx)
// ---------------------------------------------------------------------------

/// The centered dialog card (`dialog-pop`): `w-[360px] rounded-2xl border
/// border-white/[0.1] bg-popover/95 p-5 shadow-2xl` — popover tone ≈ #101010.
pub fn dialog_card(theme: &Theme) -> gpui::Div {
    div()
        .w(px(360.0))
        .p(px(DIALOG_PAD))
        .rounded(px(DIALOG_RADIUS))
        .bg(theme.surface_dialog)
        .border_1()
        .border_color(theme.border)
        .shadow_lg()
        .flex()
        .flex_col()
        .text_color(theme.text)
}

/// A [`dialog_card`] in three parts: `title`, `body` and `footer`, the
/// buttons, laid out as an `NSAlert` is: the buttons [`DIALOG_PAD`] under
/// the body. Inside a [`modal`] shorter than the card, the title and the
/// footer keep their height and the body takes what is left and scrolls; a
/// hairline then marks the edge the body runs under, as a bar's does on
/// macOS 26. `id` names the body's scroll and keys its handle in `window`.
pub fn dialog(
    theme: &Theme,
    id: impl Into<ElementId>,
    title: impl IntoElement,
    body: impl IntoElement,
    footer: impl IntoElement,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Div {
    let id = id.into();
    let scroll = window
        .use_keyed_state(id.clone(), cx, |_, _| ScrollHandle::new())
        .read(cx)
        .clone();
    // Unmeasured until the body's first layout, which decides the edges.
    if scroll.bounds().size.height == px(0.0) {
        window.request_animation_frame();
    }
    let (offset, max) = (-scroll.offset().y, scroll.max_offset().y);
    let edge = |under: bool| match under {
        true => theme.border,
        false => gpui::transparent_black(),
    };
    dialog_card(theme)
        .p_0()
        .min_h_0()
        .child(
            div()
                .flex_none()
                .px(px(DIALOG_PAD))
                .pt(px(DIALOG_PAD))
                .pb(px(DIALOG_TITLE_GAP))
                .border_b_1()
                .border_color(edge(offset > px(0.5)))
                .child(title),
        )
        .child(
            crate::scroll::scrolls(
                div()
                    .id(id)
                    .track_scroll(&scroll)
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .px(px(DIALOG_PAD)),
                crate::scroll::Axes::Vertical,
            )
            .child(body),
        )
        .child(
            div()
                .flex_none()
                .p(px(DIALOG_PAD))
                .border_t_1()
                .border_color(edge(max - offset > px(0.5)))
                .child(footer),
        )
}

/// What Cancel does when clicked.
type Press = dyn Fn(&ClickEvent, &mut Window, &mut App);
/// What the confirm does, by pointer or key.
type Activate = dyn Fn(&(), &mut Window, &mut App);

/// A dialog's buttons by the part each plays, laid out as macOS lays out an
/// alert's: `leading` at the start, then Cancel, then the prominent confirm
/// at the end, 8 apart. The buttons' ids are `(id, 0)` for Cancel and
/// `(id, 1)` for the confirm.
#[derive(IntoElement)]
pub struct DialogActions {
    id: SharedString,
    leading: Option<AnyElement>,
    cancel: Option<Box<Press>>,
    confirm: SharedString,
    on_confirm: Option<Box<Activate>>,
    destructive: bool,
}

impl DialogActions {
    /// The confirm labelled `confirm`, disabled until [`Self::on_confirm`].
    pub fn new(id: impl Into<SharedString>, confirm: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            leading: None,
            cancel: None,
            confirm: confirm.into(),
            on_confirm: None,
            destructive: false,
        }
    }

    /// A Cancel button, pressed to `cancel`.
    pub fn cancel(mut self, cancel: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.cancel = Some(Box::new(cancel));
        self
    }

    /// What the confirm does, by pointer or key.
    pub fn on_confirm(mut self, confirm: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_confirm = Some(Box::new(confirm));
        self
    }

    /// The confirm destroys something: SwiftUI's `role: .destructive`, drawn
    /// [`ButtonStyle::Destructive`].
    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }

    /// Held at the row's start, away from the buttons.
    pub fn leading(mut self, leading: impl IntoElement) -> Self {
        self.leading = Some(leading.into_any_element());
        self
    }
}

impl RenderOnce for DialogActions {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::of(cx);
        let id = self.id;
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_end()
            .gap(px(8.0))
            .children(self.leading.map(|leading| div().mr_auto().child(leading)))
            .children(self.cancel.map(|cancel| {
                theme
                    .button("Cancel", ButtonStyle::Secondary, None)
                    .id((id.clone(), 0usize))
                    .on_click(cancel)
            }))
            .child(
                Button::new((id, 1usize), self.confirm)
                    .button_style(match self.destructive {
                        true => ButtonStyle::Destructive,
                        false => ButtonStyle::Prominent,
                    })
                    .when_some(self.on_confirm, |button, confirm| button.on_press(confirm)),
            )
    }
}

/// A line of secondary text in a dialog: beside its actions, or under a
/// field.
pub fn dialog_note(theme: &Theme, text: impl Into<SharedString>) -> gpui::Div {
    div()
        .text_style(TextStyle::Subheadline)
        .text_color(theme.text_muted)
        .child(text.into())
}

/// Dialog title.
pub fn dialog_title(theme: &Theme, title: impl Into<SharedString>) -> gpui::Div {
    div()
        .text_style(TextStyle::Headline)
        .text_color(theme.text)
        .child(title.into())
}

/// Dialog body copy: `leading-relaxed text-muted-foreground`.
pub fn dialog_body(theme: &Theme, copy: impl Into<SharedString>) -> gpui::Div {
    div()
        .text_style(TextStyle::Body)
        .line_height(px(19.0))
        .text_color(theme.text_muted)
        .child(copy.into())
}

/// Pulsing skeleton rows shown while a list loads (the reference:
/// `h-7 animate-pulse rounded-md bg-white/[0.04]`). Each row enters the wave
/// after the one above it.
pub fn redacted_rows(
    _id: &'static str,
    _theme: &Theme,
    count: usize,
    painter: Painter,
    cx: &mut gpui::App,
) -> AnyElement {
    let wash = ink(0.04);
    let delta = motion::pulse_delta(&PULSE, painter, cx);
    div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .py(px(4.0))
        .children((0..count).map(move |i| {
            let phase = motion::staggered_phase(delta, i, 0.08);
            div()
                .h(px(28.0))
                .rounded(px(Theme::control_radius()))
                .bg(wash)
                .opacity(0.35 + 0.4 * motion::pulse_wave(phase))
        }))
        .into_any_element()
}
