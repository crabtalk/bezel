//! [`IconPicker`]: a glyph from the set, chosen by its Lucide name — the mark
//! Notion's icon tab and Finder's folder icons let someone give a thing.
//!
//! The picker is the popover's body, not its trigger: it renders its own
//! [`popover::popover_card`] and the host mounts it through one of
//! [`popover`]'s anchored layers, as [`crate::multi_select`] is mounted.
//!
//! The host hands it the glyphs to offer, in sections: [`icons::CATEGORIES`]
//! for every glyph the build enables, or a set of its own, which links only
//! those glyphs into the binary. It answers a name (`"rocket"`), which is what
//! a host stores; the host draws it with [`icons::Icon::named_in`] over the
//! same set.
//!
//! ```ignore
//! ui::icon_picker::init(cx);   // once, at startup (with input::init)
//! let picker = cx.new(|cx| IconPicker::new(icons::CATEGORIES, Some("rocket".into()), cx));
//! cx.subscribe(&picker, |_, _, event, _| match event {
//!     IconPickerEvent::Picked(name) => { /* store it */ }
//!     IconPickerEvent::Dismissed => { /* close the popover */ }
//! })
//! .detach();
//! ```

use std::ops::Range;

use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, KeyBinding, SharedString,
    UniformListScrollHandle, Window, actions, div, prelude::*, px,
};
use theme::{TextStyle, Theme, Typeset};

use crate::{
    icons::{self, Icons},
    input::{self, FieldEvent, TextField},
    list, popover, search,
};

actions!(bezel_icon_picker, [SelectUp, SelectDown, Confirm, Dismiss]);

/// The key context the picker claims. It wraps its query field's own context,
/// so typing goes to the field while navigation keys fall through. Left and
/// Right are the field's, and the picker takes them from it on the way down:
/// they move through the grid, never the caret.
pub const KEY_CONTEXT: &str = "IconPicker";

/// Glyphs to a line of the grid.
const COLUMNS: usize = 10;
/// One cell of the grid, square: the glyph and the wash around it.
const CELL: f32 = 28.0;
/// The glyph inside a cell.
const GLYPH: f32 = 16.0;
/// Lines of the grid on show before it scrolls.
const LINES: f32 = 8.0;
const SEARCH: &str = "Search icons…";

/// Install the bindings — [`bindings`], bound. Call once, alongside
/// [`crate::input::init`].
pub fn init(cx: &mut App) {
    cx.bind_keys(bindings());
}

/// The picker's navigation keymap, as data — see [`crate::keys`] for layering
/// over it or taking a chord away.
pub fn bindings() -> Vec<KeyBinding> {
    let ctx = Some(KEY_CONTEXT);
    vec![
        KeyBinding::new("up", SelectUp, ctx),
        KeyBinding::new("down", SelectDown, ctx),
        KeyBinding::new("enter", Confirm, ctx),
        KeyBinding::new("escape", Dismiss, ctx),
    ]
}

/// What the picker asks of its host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IconPickerEvent {
    /// A glyph was taken, by its name.
    Picked(SharedString),
    /// Escape, or a press outside the card.
    Dismissed,
}

/// One line of the grid.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Line {
    /// A category's name, over its glyphs. Not drawn while a query is typed.
    Heading(&'static str),
    /// Up to [`COLUMNS`] glyphs, as positions in [`IconPicker::shown`].
    Glyphs(Range<usize>),
}

/// The glyph grid, its query, and the glyph the arrows are on. The choice it
/// opens on is marked in the accent; arrows and the pointer move the cursor,
/// and Return or a press takes the glyph under it.
pub struct IconPicker {
    /// What it offers: sections, each a heading and its glyphs.
    set: &'static [(&'static str, Icons)],
    query: Entity<TextField>,
    text: SharedString,
    /// The glyphs the query leaves, in the order they are drawn. A glyph in
    /// two sections is here twice while there is no query, once in each.
    shown: Vec<(&'static str, &'static [u8])>,
    lines: Vec<Line>,
    /// Position in `shown`.
    active: Option<usize>,
    chosen: Option<SharedString>,
    scroll: UniformListScrollHandle,
    focus_handle: FocusHandle,
}

impl EventEmitter<IconPickerEvent> for IconPicker {}

impl IconPicker {
    /// The picker over `set`, on `chosen` where it names a glyph.
    pub fn new(
        set: &'static [(&'static str, Icons)],
        chosen: Option<SharedString>,
        cx: &mut Context<Self>,
    ) -> Self {
        let query = cx.new(|cx| search::query_field(SEARCH, cx));
        cx.subscribe(&query, |view, query, event: &FieldEvent, cx| {
            if matches!(event, FieldEvent::Changed(_)) {
                let text = query.read(cx).content().clone();
                if view.text != text {
                    view.text = text;
                    view.refilter();
                    cx.notify();
                }
            }
        })
        .detach();
        let mut view = Self {
            set,
            query,
            text: "".into(),
            shown: Vec::new(),
            lines: Vec::new(),
            active: None,
            chosen,
            scroll: UniformListScrollHandle::new(),
            focus_handle: cx.focus_handle(),
        };
        view.refilter();
        view
    }

    /// Start a fresh pick on `chosen`: an empty query with focus in it, and the
    /// cursor on the chosen glyph. Call it as the popover opens.
    pub fn reset(
        &mut self,
        chosen: Option<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.chosen = chosen;
        self.query.update(cx, |query, cx| query.clear(cx));
        self.text = "".into();
        self.refilter();
        window.focus(&self.query.focus_handle(cx), cx);
        cx.notify();
    }

    /// Work out `shown` and `lines` from the query, and put the cursor on the
    /// chosen glyph where it is shown, else on the first.
    fn refilter(&mut self) {
        self.shown.clear();
        self.lines.clear();
        let line = |shown: &mut Vec<_>, lines: &mut Vec<Line>, glyphs: &[_]| {
            for chunk in glyphs.chunks(COLUMNS) {
                let start = shown.len();
                shown.extend_from_slice(chunk);
                lines.push(Line::Glyphs(start..shown.len()));
            }
        };
        match self.text.is_empty() {
            true => {
                for (category, glyphs) in self.set {
                    self.lines.push(Line::Heading(category));
                    line(&mut self.shown, &mut self.lines, glyphs);
                }
            }
            false => {
                let mut every: Vec<(&'static str, &'static [u8])> = self
                    .set
                    .iter()
                    .flat_map(|(_, glyphs)| glyphs.iter().copied())
                    .collect();
                every.sort_by_key(|(name, _)| *name);
                every.dedup_by_key(|(name, _)| *name);
                let names: Vec<&str> = every.iter().map(|(name, _)| *name).collect();
                let found: Vec<_> = popover::filter_indices(&self.text, &names)
                    .into_iter()
                    .map(|ix| every[ix])
                    .collect();
                line(&mut self.shown, &mut self.lines, &found);
            }
        }
        let chosen = self.chosen.as_ref().and_then(|chosen| {
            self.shown
                .iter()
                .position(|(name, _)| *name == chosen.as_ref())
        });
        self.active = chosen.or((!self.shown.is_empty()).then_some(0));
        self.follow();
    }

    /// The line the glyph at `position` is drawn on, and its column there.
    fn place(&self, position: usize) -> Option<(usize, usize)> {
        self.lines
            .iter()
            .enumerate()
            .find_map(|(ix, line)| match line {
                Line::Glyphs(range) if range.contains(&position) => {
                    Some((ix, position - range.start))
                }
                _ => None,
            })
    }

    /// Scroll the active glyph's line into view.
    fn follow(&self) {
        if let Some((line, _)) = self.active.and_then(|active| self.place(active)) {
            self.scroll
                .scroll_to_item(line, gpui::ScrollStrategy::Nearest);
        }
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(active) = self.active else {
            return;
        };
        let to = active.saturating_add_signed(by);
        if to < self.shown.len() {
            self.active = Some(to);
            self.follow();
            cx.notify();
        }
    }

    /// The same column of the next glyph line above or below, or its last
    /// glyph where that line is shorter.
    fn step_line(&mut self, down: bool, cx: &mut Context<Self>) {
        let Some((line, column)) = self.active.and_then(|active| self.place(active)) else {
            return;
        };
        let mut lines: Box<dyn Iterator<Item = &Line>> = match down {
            true => Box::new(self.lines[line + 1..].iter()),
            false => Box::new(self.lines[..line].iter().rev()),
        };
        if let Some(Line::Glyphs(range)) = lines.find(|line| matches!(line, Line::Glyphs(_))) {
            self.active = Some((range.start + column).min(range.end - 1));
            self.follow();
            cx.notify();
        }
    }

    fn take(&mut self, position: usize, cx: &mut Context<Self>) {
        if let Some((name, _)) = self.shown.get(position) {
            let name = SharedString::from(*name);
            self.chosen = Some(name.clone());
            cx.emit(IconPickerEvent::Picked(name));
            cx.notify();
        }
    }

    fn left(&mut self, _: &input::Left, _: &mut Window, cx: &mut Context<Self>) {
        self.step(-1, cx);
        cx.stop_propagation();
    }

    fn right(&mut self, _: &input::Right, _: &mut Window, cx: &mut Context<Self>) {
        self.step(1, cx);
        cx.stop_propagation();
    }

    fn select_up(&mut self, _: &SelectUp, _: &mut Window, cx: &mut Context<Self>) {
        self.step_line(false, cx);
    }

    fn select_down(&mut self, _: &SelectDown, _: &mut Window, cx: &mut Context<Self>) {
        self.step_line(true, cx);
    }

    fn confirm(&mut self, _: &Confirm, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(active) = self.active {
            self.take(active, cx);
        }
    }

    fn dismiss(&mut self, _: &Dismiss, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(IconPickerEvent::Dismissed);
    }

    fn grid(&self, theme: &Theme, cx: &mut Context<Self>) -> gpui::AnyElement {
        if self.shown.is_empty() {
            return div()
                .px(px(popover::MENU_ROW_INSET))
                .py(px(8.0))
                .text_style(TextStyle::Body)
                .text_color(theme.text_muted)
                .child("No matches")
                .into_any_element();
        }
        let view = cx.entity().downgrade();
        let (lines, shown) = (self.lines.clone(), self.shown.clone());
        let (active, chosen) = (self.active, self.chosen.clone());
        let theme = theme.clone();
        div()
            .h(px(LINES * CELL))
            .child(list::virtual_list(
                "icon-picker-grid",
                lines.len(),
                px(CELL),
                &self.scroll,
                move |range, _, _| {
                    range
                        .map(|ix| match &lines[ix] {
                            Line::Heading(category) => popover::menu_heading(&theme, *category)
                                .h(px(CELL))
                                .flex()
                                .items_end()
                                .into_any_element(),
                            Line::Glyphs(glyphs) => div()
                                .flex()
                                .flex_row()
                                .children(glyphs.clone().map(|position| {
                                    let (name, glyph) = shown[position];
                                    let on = active == Some(position);
                                    let picked = chosen.as_deref() == Some(name);
                                    let view = view.clone();
                                    div()
                                        .id(("icon-picker-cell", position))
                                        .size(px(CELL))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded(px(Theme::inset_radius(
                                            Theme::surface_radius(),
                                            popover::MENU_PAD,
                                        )))
                                        .cursor_pointer()
                                        .when(on, |cell| {
                                            cell.bg(theme.card_selected_bg())
                                                .shadow(theme::glass_selected_shadows())
                                        })
                                        .on_mouse_move({
                                            let view = view.clone();
                                            move |_, _, cx| {
                                                let _ = view.update(cx, |view, cx| {
                                                    if view.active != Some(position) {
                                                        view.active = Some(position);
                                                        cx.notify();
                                                    }
                                                });
                                            }
                                        })
                                        .on_click(move |_, _, cx| {
                                            let _ =
                                                view.update(cx, |view, cx| view.take(position, cx));
                                        })
                                        .child(icons::icon(glyph).size(px(GLYPH)).text_color(
                                            match picked {
                                                true => theme.accent,
                                                false => theme.text,
                                            },
                                        ))
                                }))
                                .into_any_element(),
                        })
                        .collect()
                },
            ))
            .into_any_element()
    }
}

impl Focusable for IconPicker {
    /// The context around the query field, which holds focus while it is open
    /// — see [`IconPicker::reset`].
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for IconPicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::of(cx).clone();
        popover::popover_card(&theme)
            .w(px(COLUMNS as f32 * CELL + 2.0 * popover::MENU_PAD))
            .on_mouse_down_out(cx.listener(|_, _, _, cx| {
                cx.emit(IconPickerEvent::Dismissed);
                cx.stop_propagation();
            }))
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .capture_action(cx.listener(Self::left))
            .capture_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::select_up))
            .on_action(cx.listener(Self::select_down))
            .on_action(cx.listener(Self::confirm))
            .on_action(cx.listener(Self::dismiss))
            .child(popover::search_line(
                &theme,
                self.query.clone().into_any_element(),
            ))
            .child(self.grid(&theme, cx))
    }
}
