//! Tabs — an ordered strip of open things, one of them in front.
//!
//! Not [`toggle_group`](crate::widgets::Controls::toggle_group), which picks a
//! value out of a fixed set, and not
//! [`tab_bar`](crate::widgets::Layout::tab_bar), which switches between
//! sections of one page. A tab here has identity: it arrives, it can be closed,
//! it can be dragged past its neighbour, and the strip outlives any particular
//! membership.
//!
//! [`Strip`] is the order and the activation, and imports no gpui — closing,
//! cycling and reordering are `Vec` arithmetic, testable without a window. The
//! paint is [`bar`], [`tab`] and [`close`], with [`drop_mark`] for a drop
//! target and [`Reorder`] for a tab carried along its strip.
//!
//! What a tab *holds* never enters this module. `Id` is the caller's key, and
//! the body it opens is the caller's match on that key.
//!
//! ```ignore
//! ui::tabs::bar("panel-tabs").children(self.strip.tabs().iter().map(|id| {
//!     let key = SharedString::from(format!("panel-{id}"));
//!     let state = match self.strip.active() == Some(id) {
//!         true => tabs::State::Focused,
//!         false => tabs::State::Resting,
//!     };
//!     let close = tabs::close(&theme, key.clone(), tabs::Close::OnHover)
//!         .on_click(cx.listener(move |view, _, _, cx| view.close(id, cx)));
//!     tabs::tab(&theme, key, self.label(id).with_close(close), state)
//!         .on_click(cx.listener(move |view, _, _, cx| view.show(id, cx)))
//! }))
//! ```

use crate::{
    surface::{self, Control},
    widgets::{self, Buttons as _},
};
use gpui::{
    AnyElement, BoxShadow, Div, ElementId, Hsla, SharedString, Stateful, StyleRefinement, div,
    point, prelude::*, px,
};
use icons::Icon;
use std::cmp::Ordering;
use theme::{TextStyle, Theme, Typeset};

mod bar;
mod reorder;

pub use bar::TabBar;

pub use reorder::{Bar, Move, OutsideDrop, Reorder};

/// An ordered set of tabs, one of them active.
///
/// `Id` is whatever names a tab to its owner — a counter, a path, a layout
/// member. Identity is `PartialEq`, so an id that compares equal to one already
/// in the strip is the same tab.
///
/// A strip with tabs in it always has one in front: [`Self::active`] is `None`
/// only while [`Self::is_empty`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Strip<Id> {
    order: Vec<Id>,
    active: Option<Id>,
}

impl<Id> Default for Strip<Id> {
    fn default() -> Self {
        Self {
            order: Vec::new(),
            active: None,
        }
    }
}

impl<Id: Clone + PartialEq> FromIterator<Id> for Strip<Id> {
    /// The first of the run is the one in front.
    fn from_iter<T: IntoIterator<Item = Id>>(iter: T) -> Self {
        let order: Vec<Id> = iter.into_iter().collect();
        let active = order.first().cloned();
        Self { order, active }
    }
}

impl<Id: Clone + PartialEq> Strip<Id> {
    pub fn new() -> Self {
        Self::default()
    }

    /// The tabs, left to right.
    pub fn tabs(&self) -> &[Id] {
        &self.order
    }

    pub fn active(&self) -> Option<&Id> {
        self.active.as_ref()
    }

    pub fn len(&self) -> usize {
        self.order.len()
    }

    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    pub fn contains(&self, id: &Id) -> bool {
        self.order.contains(id)
    }

    pub fn index_of(&self, id: &Id) -> Option<usize> {
        self.order.iter().position(|held| held == id)
    }

    /// Bring `id` to the front, adding it at the end of the strip if it is not
    /// already there. An id that *is* there keeps its place.
    pub fn open(&mut self, id: Id) {
        if !self.contains(&id) {
            self.order.push(id.clone());
        }
        self.active = Some(id);
    }

    /// Bring an existing tab to the front. `false`, and nothing moves, when it
    /// is not in the strip.
    pub fn activate(&mut self, id: &Id) -> bool {
        let held = self.contains(id);
        if held {
            self.active = Some(id.clone());
        }
        held
    }

    /// Take a tab out. `false` when it was not in the strip.
    ///
    /// Closing the tab in front hands the front to its right-hand neighbour,
    /// or to the new last tab when it had none. Closing any other tab leaves
    /// the front where it is.
    pub fn close(&mut self, id: &Id) -> bool {
        let Some(at) = self.index_of(id) else {
            return false;
        };
        self.order.remove(at);
        if self.active.as_ref() == Some(id) {
            self.active = self.order.get(at).or_else(|| self.order.last()).cloned();
        }
        true
    }

    /// Step the front `step` tabs along, wrapping at both ends. Whether the
    /// front changed: an empty strip, a lone tab and a whole lap do not move.
    pub fn cycle(&mut self, step: isize) -> bool {
        if self.order.is_empty() {
            return false;
        }
        let len = self.order.len() as isize;
        let at = self
            .active
            .as_ref()
            .and_then(|id| self.index_of(id))
            .unwrap_or(0) as isize;
        let next = self
            .order
            .get((at + step).rem_euclid(len) as usize)
            .cloned();
        if next == self.active {
            return false;
        }
        self.active = next;
        true
    }

    /// Move the tab at `from` so that it sits at `to`. Out-of-range ends are
    /// ignored rather than clamped: a drag that left the strip did not mean the
    /// last slot.
    ///
    /// The front is held by identity, so reordering never changes which tab is
    /// in front.
    pub fn reorder(&mut self, from: usize, to: usize) {
        if from == to || from >= self.order.len() || to >= self.order.len() {
            return;
        }
        let moved = self.order.remove(from);
        self.order.insert(to, moved);
    }

    /// Carry `id` `travel` pixels along the strip from its slot, positive to
    /// the right, passing every neighbour whose centre its own centre crosses.
    ///
    /// Returns the tabs passed, in the order passed, and the travel left over
    /// past the new slot. `width` measures a tab; a tab it cannot measure is
    /// not passed, and neither is anything beyond it.
    pub fn carry(
        &mut self,
        id: &Id,
        travel: f32,
        width: impl Fn(&Id) -> Option<f32>,
    ) -> (Vec<Id>, f32) {
        let mut passed = Vec::new();
        let (Some(mut at), Some(own)) = (self.index_of(id), width(id)) else {
            return (passed, travel);
        };
        let mut travel = travel;
        loop {
            let next = match travel.partial_cmp(&0.0) {
                Some(Ordering::Greater) => at + 1,
                Some(Ordering::Less) if at > 0 => at - 1,
                _ => break,
            };
            let Some(neighbour) = self.order.get(next).cloned() else {
                break;
            };
            let Some(theirs) = width(&neighbour) else {
                break;
            };
            if travel.abs() <= (own + theirs) / 2.0 + GAP {
                break;
            }
            travel -= travel.signum() * (theirs + GAP);
            self.order.swap(at, next);
            passed.push(neighbour);
            at = next;
        }
        (passed, travel)
    }
}

/// What a tab shows.
#[derive(Default)]
pub struct Label {
    text: SharedString,
    lead: Option<Lead>,
    badge: Option<SharedString>,
    mark: Option<Icon>,
    close: Option<AnyElement>,
}

/// What stands before a tab's text.
enum Lead {
    Icon(Icon),
    Drawn(AnyElement),
}

impl Label {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            ..Default::default()
        }
    }

    /// A glyph before the text — what kind of thing the tab is on.
    pub fn with_icon(mut self, icon: impl Into<Icon>) -> Self {
        self.lead = Some(Lead::Icon(icon.into()));
        self
    }

    /// A drawn element before the text, in place of [`Self::with_icon`]'s
    /// glyph: an animated mark, a status. Centred in the icon's box, and free
    /// to paint past it.
    pub fn with_lead(mut self, lead: impl IntoElement) -> Self {
        self.lead = Some(Lead::Drawn(lead.into_any_element()));
        self
    }

    /// A quiet trailing note: a line number, a reference, a count. It does not
    /// truncate, so keep it to a few characters.
    pub fn with_badge(mut self, badge: impl Into<SharedString>) -> Self {
        self.badge = Some(badge.into());
        self
    }

    /// A mark beside the label — unsaved work, a running job, something
    /// unread.
    ///
    /// Painted at [`MARK_SIZE`] in the tab's own tone, outside the truncating
    /// label so a long name cannot hide it. Lucide's round glyphs are outlines;
    /// [`Icon::solid`] fills one.
    pub fn mark(mut self, mark: impl Into<Icon>) -> Self {
        self.mark = Some(mark.into());
        self
    }

    /// The tab's `×`, from [`close`] built with the tab's own `key`. Pinned to
    /// the tab's leading edge on macOS and iOS and its trailing edge
    /// elsewhere, with the same room kept at the other edge so the label
    /// stays centred and never runs under it.
    pub fn with_close(mut self, close: impl IntoElement) -> Self {
        self.close = Some(close.into_any_element());
        self
    }
}

/// How a tab reads.
///
/// `Front` and `Focused` are separate because a window can hold several strips:
/// a background pane's own front tab still has to say what is under it, while
/// only one tab in the window has the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Behind another tab of its strip.
    Resting,
    /// In front of its strip, in a pane without the keyboard.
    Front,
    /// The tab holding the keyboard. One per window.
    Focused,
}

impl State {
    /// The label's ink.
    pub fn tint(self, theme: &Theme) -> Hsla {
        match self {
            Self::Resting => theme.text_muted,
            Self::Front | Self::Focused => theme.text,
        }
    }
}

/// What a reorderable strip's tabs stand on — see [`Bar::on_track`]. A track
/// and its tabs are capsules, a [`Track::Flat`]'s rounded as a control is; the
/// tabs share its width equally down to
/// [`TRACK_MIN_WIDTH`], their labels centred, and a line parts two resting
/// neighbours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Track {
    /// The segmented control's track, its border drawn.
    Bordered,
    /// The same wash with no border.
    Bare,
    /// No wash and no border.
    Flat,
}

/// When a tab's `×` is on show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Close {
    Always,
    /// While the pointer is over the tab; always where the platform's input
    /// does not hover ([`theme::HOVERS`]).
    OnHover,
}

/// The edge of a tab a drop lands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Leading,
    Trailing,
}

impl Side {
    /// Where a tab moved from `from` to `to` lands on the tab whose place it
    /// takes: its trailing edge moving right, its leading edge moving left.
    /// `None` when it stays put.
    pub fn of(from: usize, to: usize) -> Option<Self> {
        match from.cmp(&to) {
            Ordering::Less => Some(Self::Trailing),
            Ordering::Greater => Some(Self::Leading),
            Ordering::Equal => None,
        }
    }
}

/// A [`tab`]'s drop mark, for its `drag_over` style: a 1px accent line on
/// `side`, in the gap beside the tab. A shadow, so the tab's layout does not
/// move.
pub fn drop_mark(style: StyleRefinement, side: Side, theme: &Theme) -> StyleRefinement {
    let x = match side {
        Side::Leading => px(-1.0),
        Side::Trailing => px(1.0),
    };
    style.shadow(vec![BoxShadow {
        color: theme.accent.opacity(0.6),
        offset: point(x, px(0.0)),
        blur_radius: px(0.0),
        spread_radius: px(0.0),
        inset: false,
    }])
}

/// How wide one tab grows before its label truncates.
pub const MAX_WIDTH: f32 = 180.0;

/// The narrowest a tab on a [`Track`] gets before its strip scrolls.
pub const TRACK_MIN_WIDTH: f32 = 120.0;

/// The height callers reserve for a tab track.
pub const TRACK_HEIGHT: f32 = 30.0;

/// The padding between a [`Track`]'s border and its tabs.
const TRACK_PAD: f32 = 1.0;

/// The box [`Label::mark`] paints in. Lucide's `circle-small` inks 14 of its 24
/// units, which puts a solid one at 6px across.
pub const MARK_SIZE: f32 = 10.0;

/// Gap between tabs.
const GAP: f32 = 2.0;
/// Inset at a tab's ends, and the gap between what it holds.
pub const TAB_PAD: f32 = 8.0;
/// The box a [`close`] button stands in: its glyph and its padding.
const CLOSE_SIZE: f32 = 15.0;
/// Whether a tab's `×` sits at its leading edge. Terminal's tabs on macOS 26
/// put it there, measured 2026-11-30.
const CLOSE_LEADS: bool = cfg!(any(target_os = "macos", target_os = "ios"));
/// The box a tab's icon, or what stands in its place, is laid in.
const ICON_SIZE: f32 = 14.0;

/// The strip. Tabs go in it; a `+`, a `···` and anything else on the row are
/// the caller's, outside this.
///
/// It scrolls sideways once the tabs no longer fit, by wheel and trackpad; it
/// draws no scrollbar. Without [`TabBar::track_scroll`] it keeps its offset
/// across renders under `id`.
/// `min_w_0` is what allows
/// that — a flex child's `min-width: auto` refuses to shrink below its content,
/// so without it the strip grows past its row instead of scrolling.
pub fn bar(id: impl Into<ElementId>) -> TabBar {
    TabBar::new(id.into())
}

/// One tab. Its `×` goes in through [`Label::with_close`], built by [`close`]
/// with the same `key`.
///
/// `key` names both the element and the hover group [`Close::OnHover`] reads,
/// so the two are derived from one string rather than written twice.
///
/// Every tab but a [`State::Focused`] one takes its own `hover`, and gpui panics
/// on a second one: reach for [`Close::OnHover`]'s group, or a `group_hover` of
/// your own, rather than chaining `.hover(..)` onto what this returns.
pub fn tab(theme: &Theme, key: impl Into<SharedString>, label: Label, state: State) -> Control {
    let key = key.into();
    let group = group_of(&key);
    let tint = state.tint(theme);
    let wash = theme.element_hover;
    let reserve = label.close.is_some().then_some(TAB_PAD + CLOSE_SIZE + 6.0);
    chip(theme, state)
        .id(ElementId::from(SharedString::from(format!("tab-{key}"))))
        .role(gpui::Role::Tab)
        .aria_label(label.text.clone())
        .aria_selected(state != State::Resting)
        .group(group)
        // Sized to its label, not to the bar: a tab stretched across the strip
        // reads as a field rather than a label.
        .flex_none()
        .max_w(px(MAX_WIDTH))
        .cursor_pointer()
        .when(state != State::Focused, |el| {
            el.hover(move |el| el.bg(wash))
        })
        .children(label.lead.map(|lead| {
            match lead {
                Lead::Icon(icon) => crate::icons::icon(icon)
                    .size(px(ICON_SIZE))
                    .flex_none()
                    .text_color(theme.text_muted)
                    .into_any_element(),
                Lead::Drawn(drawn) => div()
                    .size(px(ICON_SIZE))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(drawn)
                    .into_any_element(),
            }
        }))
        .child(div().min_w_0().truncate().child(label.text))
        .children(label.mark.map(|mark| {
            crate::icons::icon(mark)
                .size(px(MARK_SIZE))
                .flex_none()
                .text_color(tint)
        }))
        .children(label.badge.map(|badge| {
            div()
                .flex_none()
                .text_style(TextStyle::Caption)
                .text_color(theme.text_faint)
                .child(badge)
        }))
        .when_some(reserve, |el, reserve| el.relative().px(px(reserve)))
        .children(label.close.map(|close| {
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .map(|edge| match CLOSE_LEADS {
                    true => edge.left(px(TAB_PAD)),
                    false => edge.right(px(TAB_PAD)),
                })
                .flex()
                .items_center()
                .child(close)
        }))
}

/// A tab's frame without its label: its height, inset, corners and ring
/// slot, the label's ink for `state`, and the selected wash and ring while
/// [`State::Focused`]. What [`tab`] is drawn on, for a label that is not a
/// [`Label`].
pub fn chip(theme: &Theme, state: State) -> Control {
    Control::new(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(6.0))
            .h(px(Theme::BUTTON_HEIGHT))
            .px(px(TAB_PAD))
            .rounded(px(Theme::control_radius()))
            // The slot `focus::focusable` fills, kept whether or not it is filled:
            // gpui sizes border-box, so a border that arrived with the ring would
            // shift the label by a pixel.
            .border_1()
            .border_color(widgets::RING_SLOT)
            .text_style(TextStyle::Callout)
            .text_color(state.tint(theme))
            .when(state == State::Focused, |el| {
                el.bg(theme.card_selected_bg())
                    .shadow(theme::glass_selected_shadows())
            }),
        state == State::Focused && surface::native_selection_on_chrome(theme),
    )
}

/// A tab's `×`, for the `key` its [`tab`] was built with. The click is the
/// caller's. It stops mouse-down propagation, so a press on it neither clicks
/// nor picks up the tab under it.
pub fn close(theme: &Theme, key: impl Into<SharedString>, when: Close) -> Stateful<Div> {
    let key = key.into();
    let button = theme
        .ghost(ElementId::from(SharedString::from(format!(
            "tab-close-{key}"
        ))))
        .flex_none()
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .p(px(2.0))
        .child(
            crate::icons::icon(crate::icons::glyph::X)
                .size(px(11.0))
                .text_color(theme.text_muted),
        );
    match when {
        Close::OnHover if theme::HOVERS => button
            .invisible()
            .group_hover(group_of(&key), |el| el.visible()),
        Close::Always | Close::OnHover => button,
    }
}

/// The hover group a tab and its `×` share.
fn group_of(key: &SharedString) -> SharedString {
    SharedString::from(format!("tab-{key}"))
}
