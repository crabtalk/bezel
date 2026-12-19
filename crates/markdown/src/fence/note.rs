//! The note under a fence's code: why the code was not painted, selectable and
//! copied as plain text.

use crate::{
    AppExt as _, Block, BlockKind, BlockLayouts, Cursor, Doc, Editing, Selection, Text, Typography,
    fence::{CODE_PADDING_X, CODE_PADDING_Y},
    render::selectable::{self, Pointer},
};
use gpui::{
    AnyElement, App, Context, FocusHandle, MouseButton, Render, SharedString, Window, div,
    prelude::*, px,
};
use std::{ops::Range, rc::Rc};
use theme::{Metrics, TextStyle, Theme};
use ui::input::{Granularity, drag_selection};

/// The debug selector on a [`fence_note`].
pub const NOTE_SELECTOR: &str = "fence-note";

/// A note across the bottom of a [`crate::fence::fence_panel`] under the code
/// of the fence at `block`, its lines kept as written. A press on it selects
/// in it and goes no further.
pub fn fence_note(
    note: SharedString,
    block: usize,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let view = window.use_keyed_state(("md-fence-note", block), cx, |window, cx| {
        Note::new(note.clone(), window, cx)
    });
    if view.read(cx).note != note {
        view.update(cx, |view, cx| view.set(note, cx));
    }
    view.into_any_element()
}

struct Note {
    note: SharedString,
    doc: Rc<Doc>,
    layouts: BlockLayouts,
    selection: Option<Selection>,
    /// The unit the press selected by and the span it took, while the button
    /// is down.
    pressed: Option<(Granularity, Range<Cursor>)>,
    focus: FocusHandle,
}

impl Note {
    fn new(note: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        cx.on_blur(&focus, window, |note, _, cx| {
            note.selection = None;
            cx.notify();
        })
        .detach();
        Self {
            doc: Self::doc(&note),
            note,
            layouts: BlockLayouts::default(),
            selection: None,
            pressed: None,
            focus,
        }
    }

    fn doc(note: &str) -> Rc<Doc> {
        Rc::new(Doc {
            blocks: vec![Block::new(BlockKind::Paragraph(Text::plain(note))).into()],
        })
    }

    fn set(&mut self, note: SharedString, cx: &mut Context<Self>) {
        self.doc = Self::doc(&note);
        self.note = note;
        self.selection = None;
        self.pressed = None;
        cx.notify();
    }

    fn point(&mut self, pointer: Pointer) {
        match pointer {
            Pointer::Down(cursor, unit) => {
                let span = cursor.span(unit, &self.doc);
                self.selection = Some(Selection::new(span.start, span.end));
                self.pressed = Some((unit, span));
            }
            Pointer::Move(cursor) => {
                if let Some((unit, pressed)) = self.pressed.clone() {
                    let (anchor, head) = drag_selection(pressed, cursor.span(unit, &self.doc));
                    self.selection = Some(Selection::new(anchor, head));
                }
            }
            Pointer::Up => self.pressed = None,
        }
    }
}

impl Render for Note {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::of(cx).clone();
        let text = selectable::render_with(
            "md-fence-note-text",
            &self.doc,
            &self.layouts,
            self.selection,
            self.pressed.is_some(),
            Editing {
                text_color: Some(theme.danger),
                font: Some(theme.font_mono.clone()),
                typography: Some(Typography {
                    body: Metrics::from(TextStyle::Subheadline),
                    ..cx.typography()
                }),
                ..Editing::default()
            },
            window,
            cx,
            |note, pointer, cx| {
                note.point(pointer);
                cx.notify();
            },
        );
        // The press stops around the surface, once it has focused the note:
        // the editor the fence sits in would put its caret in the fence.
        div()
            .debug_selector(|| NOTE_SELECTOR.into())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .px(px(CODE_PADDING_X))
            .py(px(CODE_PADDING_Y))
            .border_t_1()
            .border_color(theme.border)
            .child(selectable::surface(&self.focus, &self.doc, self.selection, cx).child(text))
    }
}
