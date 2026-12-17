//! Coalescing is the whole design, so it is what these pin: a run of typing is
//! one step, and anything that breaks the run starts another.

use editor::{EditKind, History, Mode, Run};
use markdown::{parse::parse, *};
use std::rc::Rc;

fn body(block: usize, offset: usize) -> Selection {
    Selection::at(Cursor::new(block, Part::Body, offset))
}

/// Type `text` one character at a time, recording each keystroke the way the
/// editor does.
fn type_out(
    history: &mut History,
    run: &mut Run,
    doc: &mut Doc,
    mut at: Selection,
    text: &str,
) -> Selection {
    for ch in text.chars() {
        record(history, run, EditKind::Insert, doc, at);
        let splice = doc.replace(at, Text::plain(ch.to_string()));
        at = Selection::at(splice.caret);
        run.landed(EditKind::Insert, at);
    }
    at
}

/// Record an edit of `kind` the way the editor does.
fn record(history: &mut History, run: &mut Run, kind: EditKind, doc: &Doc, at: Selection) {
    let joins = run.joins(kind, at) && history.can_undo();
    if !joins {
        run.interrupt();
    }
    history.record(joins, Mode::Blocks, Rc::new(doc.clone()), at, &[]);
}

#[test]
fn a_run_of_typing_undoes_as_one_step() {
    let mut history = History::default();
    let mut run = Run::default();
    let mut doc = parse("");
    let at = type_out(&mut history, &mut run, &mut doc, body(0, 0), "hello");
    assert_eq!(serialize(&doc), "hello");

    let back = history
        .undo(Mode::Blocks, Rc::new(doc.clone()), at, &[])
        .expect("one step to take")
        .doc;
    assert_eq!(serialize(&back), "", "the whole word came back at once");
    assert!(
        history.undo(Mode::Blocks, back.clone(), at, &[]).is_none(),
        "and it was the only step"
    );
}

#[test]
fn a_motion_between_two_runs_makes_two_steps() {
    let mut history = History::default();
    let mut run = Run::default();
    let mut doc = parse("");
    let at = type_out(&mut history, &mut run, &mut doc, body(0, 0), "one");
    // Anything that is not an edit ends the group.
    run.interrupt();
    let at = type_out(&mut history, &mut run, &mut doc, at, "two");
    assert_eq!(serialize(&doc), "onetwo");

    let back = history
        .undo(Mode::Blocks, Rc::new(doc.clone()), at, &[])
        .expect("the second run")
        .doc;
    assert_eq!(serialize(&back), "one");
    let back = history
        .undo(Mode::Blocks, back.clone(), at, &[])
        .expect("the first run")
        .doc;
    assert_eq!(serialize(&back), "");
}

#[test]
fn typing_somewhere_else_starts_a_new_step() {
    let mut history = History::default();
    let mut run = Run::default();
    let mut doc = parse("alpha\n\nbeta");
    let at = type_out(&mut history, &mut run, &mut doc, body(0, 5), "X");
    // No interrupt — the caret simply is not where the last edit left it.
    let jumped = body(1, 4);
    let at2 = type_out(&mut history, &mut run, &mut doc, jumped, "Y");
    assert_eq!(serialize(&doc), "alphaX\n\nbetaY");

    let back = history
        .undo(Mode::Blocks, Rc::new(doc.clone()), at2, &[])
        .expect("the second block")
        .doc;
    assert_eq!(serialize(&back), "alphaX\n\nbeta");
    let back = history
        .undo(Mode::Blocks, back.clone(), at, &[])
        .expect("the first")
        .doc;
    assert_eq!(serialize(&back), "alpha\n\nbeta");
}

#[test]
fn a_structural_edit_never_coalesces() {
    let mut history = History::default();
    let mut run = Run::default();
    let mut doc = parse("ab");
    for _ in 0..2 {
        record(
            &mut history,
            &mut run,
            EditKind::Structure,
            &doc,
            body(0, 1),
        );
        doc.split(0, 1);
        run.landed(EditKind::Structure, body(0, 1));
    }
    assert!(
        history
            .undo(Mode::Blocks, Rc::new(doc.clone()), body(0, 1), &[])
            .is_some()
    );
    // The second step is still there, which a coalesced pair would not leave.
    assert!(
        history
            .undo(Mode::Blocks, Rc::new(doc.clone()), body(0, 1), &[])
            .is_some()
    );
}

#[test]
fn redo_replays_what_undo_took() {
    let mut history = History::default();
    let mut run = Run::default();
    let mut doc = parse("");
    let at = type_out(&mut history, &mut run, &mut doc, body(0, 0), "text");

    let step = history
        .undo(Mode::Blocks, Rc::new(doc.clone()), at, &[])
        .unwrap();
    let (back, back_at) = (step.doc, step.selection);
    assert_eq!(serialize(&back), "");
    let forward = history
        .redo(Mode::Blocks, back.clone(), back_at, &[])
        .expect("a step to replay")
        .doc;
    assert_eq!(serialize(&forward), "text");
}

#[test]
fn a_fresh_edit_drops_the_redo_stack() {
    let mut history = History::default();
    let mut run = Run::default();
    let mut doc = parse("");
    let at = type_out(&mut history, &mut run, &mut doc, body(0, 0), "one");
    let step = history
        .undo(Mode::Blocks, Rc::new(doc.clone()), at, &[])
        .unwrap();
    let (back, back_at) = (step.doc, step.selection);

    let mut doc = Doc::clone(&back);
    type_out(&mut history, &mut run, &mut doc, back_at, "two");
    assert!(
        history
            .redo(Mode::Blocks, Rc::new(doc.clone()), back_at, &[])
            .is_none(),
        "redo cannot resurrect a branch the document has diverged from"
    );
}

#[test]
fn the_limit_bounds_what_is_kept() {
    let mut history = History::with_limit(3);
    let mut run = Run::default();
    let mut doc = parse("");
    let mut at = body(0, 0);
    for word in ["a", "b", "c", "d", "e"] {
        run.interrupt();
        at = type_out(&mut history, &mut run, &mut doc, at, word);
    }
    let mut steps = 0;
    let mut state = Rc::new(doc.clone());
    while let Some(step) = history.undo(Mode::Blocks, state.clone(), at, &[]) {
        state = step.doc;
        steps += 1;
    }
    assert_eq!(steps, 3, "the oldest steps fall off the front");
}
