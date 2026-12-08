//! Two editors on one document: one text, a caret each.

use editor::{Anchor, AnchorId, ApplyError, Document, DocumentEvent, Editor, Mode, SourceEdit};
use gpui::{
    AppContext as _, Context, Entity, Focusable, IntoElement, Render, TestAppContext,
    VisualTestContext, Window, div, prelude::*,
};
use markdown::{Cursor, Part, Selection};
use std::{cell::RefCell, rc::Rc};

/// Every change a document reported, as `(revision, edits)`.
type Reports = Rc<RefCell<Vec<(u64, Vec<SourceEdit>)>>>;

struct Pair {
    left: Entity<Editor>,
    right: Entity<Editor>,
}

impl Render for Pair {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .child(div().flex_1().child(self.left.clone()))
            .child(div().flex_1().child(self.right.clone()))
    }
}

fn open(
    source: &str,
    cx: &mut TestAppContext,
) -> (Entity<Editor>, Entity<Editor>, VisualTestContext) {
    cx.update(|cx| {
        theme::Theme::install(theme::Appearance::Dark, cx);
        editor::init(cx);
    });
    let window = cx.add_window(|_, cx| {
        let document = cx.new(|cx| Document::new(source, cx));
        Pair {
            left: cx.new(|cx| Editor::for_document(document.clone(), cx)),
            right: cx.new(|cx| Editor::for_document(document, cx)),
        }
    });
    let pair = window.root(cx).unwrap();
    let (left, right) = cx.update(|cx| {
        let pair = pair.read(cx);
        (pair.left.clone(), pair.right.clone())
    });
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.update(|window, cx| window.focus(&left.read(cx).focus_handle(cx), cx));
    visual.run_until_parked();
    (left, right, visual)
}

fn at(offset: usize) -> Selection {
    Selection::at(Cursor::new(0, Part::Body, offset))
}

#[gpui::test]
fn typing_in_one_editor_shows_in_the_other(cx: &mut TestAppContext) {
    let (left, right, mut cx) = open("alpha", cx);
    cx.update(|_, cx| {
        left.update(cx, |editor, cx| editor.select(at(0), cx));
        right.update(cx, |editor, cx| editor.select(at(5), cx));
    });
    cx.simulate_input("X");
    cx.run_until_parked();

    assert_eq!(cx.update(|_, cx| right.read(cx).source()), "Xalpha");
    assert_eq!(
        cx.update(|_, cx| right.read(cx).selection()),
        at(6),
        "the caret behind the edit is carried past it"
    );
    assert_eq!(cx.update(|_, cx| left.read(cx).selection()), at(1));
}

#[gpui::test]
fn either_editor_undoes_the_shared_history(cx: &mut TestAppContext) {
    let (left, right, mut cx) = open("alpha", cx);
    cx.update(|_, cx| left.update(cx, |editor, cx| editor.select(at(5), cx)));
    cx.simulate_input(" beta");
    cx.run_until_parked();
    cx.update(|window, cx| window.focus(&right.read(cx).focus_handle(cx), cx));
    cx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-z"
    } else {
        "ctrl-z"
    });
    cx.run_until_parked();

    assert_eq!(cx.update(|_, cx| left.read(cx).source()), "alpha");
    assert_eq!(cx.update(|_, cx| right.read(cx).source()), "alpha");
}

#[gpui::test]
fn a_switch_of_form_reaches_every_editor(cx: &mut TestAppContext) {
    let (left, right, mut cx) = open("# Title\n\nbody", cx);
    cx.update(|_, cx| left.update(cx, |editor, cx| editor.set_mode(Mode::Source, cx)));
    cx.run_until_parked();

    assert_eq!(cx.update(|_, cx| right.read(cx).mode()), Mode::Source);
    assert_eq!(
        cx.update(|_, cx| right.read(cx).source()),
        "# Title\n\nbody"
    );
}

#[gpui::test]
fn an_edit_and_a_switch_leave_the_other_blocks_bytes(cx: &mut TestAppContext) {
    let (left, right, mut cx) = open("*  first\n\nSetext\n======\n\nlast\n", cx);
    cx.update(|_, cx| {
        left.update(cx, |editor, cx| {
            editor.select(Selection::at(Cursor::new(2, Part::Body, 4)), cx)
        })
    });
    cx.simulate_input("!");
    cx.run_until_parked();
    assert_eq!(
        cx.update(|_, cx| right.read(cx).source()),
        "*  first\n\nSetext\n======\n\nlast!\n"
    );

    cx.update(|_, cx| left.update(cx, |editor, cx| editor.set_mode(Mode::Source, cx)));
    cx.run_until_parked();
    assert_eq!(
        cx.update(|_, cx| right.read(cx).source()),
        "*  first\n\nSetext\n======\n\nlast!\n"
    );
}

/// Collect every change `document` reports with edits.
fn reports(document: &Entity<Document>, cx: &mut VisualTestContext) -> Reports {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let sink = seen.clone();
    cx.update(|_, cx| {
        cx.subscribe(document, move |_, event: &DocumentEvent, _| {
            if !event.edits.is_empty() {
                sink.borrow_mut()
                    .push((event.revision, event.edits.clone()));
            }
        })
        .detach()
    });
    seen
}

fn document_of(editor: &Entity<Editor>, cx: &mut VisualTestContext) -> Entity<Document> {
    cx.update(|_, cx| editor.read(cx).document().clone())
}

fn undo(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-z"
    } else {
        "ctrl-z"
    });
    cx.run_until_parked();
}

#[gpui::test]
fn typing_reports_the_bytes_it_replaced_in_the_markdown(cx: &mut TestAppContext) {
    let (left, _right, mut cx) = open("# Title\n\nbody", cx);
    let document = document_of(&left, &mut cx);
    let seen = reports(&document, &mut cx);
    cx.update(|_, cx| {
        left.update(cx, |editor, cx| {
            editor.select(Selection::at(Cursor::new(1, Part::Body, 4)), cx)
        })
    });
    cx.simulate_input("!");
    cx.run_until_parked();
    undo(&mut cx);

    assert_eq!(
        *seen.borrow(),
        vec![
            (0, vec![SourceEdit::new(13..13, "!")]),
            (1, vec![SourceEdit::new(13..14, "")]),
        ]
    );
    assert_eq!(cx.update(|_, cx| document.read(cx).revision()), 2);
}

#[gpui::test]
fn an_applied_edit_is_one_undo_step(cx: &mut TestAppContext) {
    let (left, right, mut cx) = open("alpha one\n\nbravo two", cx);
    let document = document_of(&left, &mut cx);
    let seen = reports(&document, &mut cx);
    let edits = [
        SourceEdit::new(0..5, "omega"),
        SourceEdit::new(11..11, "big "),
    ];
    cx.update(|_, cx| document.update(cx, |document, cx| document.apply(0, &edits, cx)))
        .unwrap();
    cx.run_until_parked();

    assert_eq!(
        cx.update(|_, cx| right.read(cx).source()),
        "omega one\n\nbig bravo two"
    );
    assert_eq!(*seen.borrow(), vec![(0, edits.to_vec())]);

    undo(&mut cx);
    assert_eq!(
        cx.update(|_, cx| right.read(cx).source()),
        "alpha one\n\nbravo two"
    );
    assert_eq!(cx.update(|_, cx| document.read(cx).revision()), 2);
}

#[gpui::test]
fn carets_and_anchors_ride_through_an_applied_edit(cx: &mut TestAppContext) {
    let (left, right, mut cx) = open("alpha one\n\nbravo two", cx);
    let document = document_of(&left, &mut cx);
    let two = Selection::new(Cursor::new(1, Part::Body, 6), Cursor::new(1, Part::Body, 9));
    cx.update(|_, cx| {
        right.update(cx, |editor, cx| {
            editor.select(Selection::at(Cursor::new(1, Part::Body, 5)), cx)
        });
        document.update(cx, |document, cx| {
            document.set_anchors(vec![Anchor::new(AnchorId(1), two)], cx)
        });
    });
    cx.update(|_, cx| {
        document.update(cx, |document, cx| {
            document.apply(0, &[SourceEdit::new(11..11, "big ")], cx)
        })
    })
    .unwrap();
    cx.run_until_parked();

    assert_eq!(
        cx.update(|_, cx| right.read(cx).selection()),
        Selection::at(Cursor::new(1, Part::Body, 9))
    );
    assert_eq!(
        cx.update(|_, cx| document.read(cx).anchors()[0].range),
        Selection::new(
            Cursor::new(1, Part::Body, 10),
            Cursor::new(1, Part::Body, 13)
        )
    );
}

#[gpui::test]
fn an_edit_for_an_old_revision_is_refused(cx: &mut TestAppContext) {
    let (left, _right, mut cx) = open("alpha", cx);
    let document = document_of(&left, &mut cx);
    cx.update(|_, cx| left.update(cx, |editor, cx| editor.select(at(5), cx)));
    cx.simulate_input("!");
    cx.run_until_parked();

    let refused = cx.update(|_, cx| {
        document.update(cx, |document, cx| {
            document.apply(0, &[SourceEdit::new(0..0, "X")], cx)
        })
    });
    assert_eq!(
        refused,
        Err(ApplyError::Stale {
            given: 0,
            current: 1
        })
    );
    assert_eq!(cx.update(|_, cx| document.read(cx).source()), "alpha!");
}
