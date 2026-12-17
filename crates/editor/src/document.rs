//! The document every editor on it shares.
//!
//! An [`Editor`](crate::Editor) is one view of a [`Document`]: its caret, its
//! menus, its scroll and its layout are its own, and the text, the form it is
//! edited in, the comment anchors and the undo stack are the document's. Two
//! editors on one document show the same text as it is typed.
//!
//! Each editor holds a snapshot of the document and edits that, then hands
//! the result back; the document tells every other editor on it, which takes
//! the new snapshot and carries its caret through what changed.

use gpui::{Context, EntityId, EventEmitter};
use markdown::{AppExt as _, Block, BlockKind, Cursor, Doc, Part, Selection, Synced, Text};
use std::{cell::RefCell, fmt, ops::Range, rc::Rc};

use crate::{
    anchor::{Anchor, Delta, SourceAnchor, SourceRanges},
    editor::{
        Mode,
        mode::{source_of, switch},
    },
    history::History,
};

/// A document, and a count of the changes made to it.
///
/// Reads go through `Deref`. [`Tracked::edit`] and [`Tracked::set`] are the
/// only ways to change it, and both move [`Tracked::revision`], so something
/// derived from a revision is current while the revision is. Cloning is
/// cheap: the document is shared until one of the clones is edited.
#[derive(Clone)]
pub(crate) struct Tracked {
    doc: Rc<Doc>,
    revision: u64,
}

impl Tracked {
    fn new(doc: Rc<Doc>) -> Self {
        Self { doc, revision: 0 }
    }

    pub(crate) fn edit(&mut self) -> &mut Doc {
        self.revision += 1;
        Rc::make_mut(&mut self.doc)
    }

    pub(crate) fn set(&mut self, doc: Doc) {
        self.share(Rc::new(doc));
    }

    /// [`Self::set`] to a document held elsewhere, shared until edited.
    pub(crate) fn share(&mut self, doc: Rc<Doc>) {
        self.revision += 1;
        self.doc = doc;
    }

    pub(crate) fn shared(&self) -> Rc<Doc> {
        self.doc.clone()
    }

    /// Give an empty document a block to hold a caret, and say whether one
    /// was needed.
    ///
    /// A [`Doc`] with no blocks is a legitimate document — it is what
    /// `parse("")` returns — but it is not something that can be edited:
    /// nothing paints, so there is no caret and no placeholder, and neither a
    /// click nor a hit test has a target to find.
    pub(crate) fn ensure_block(&mut self) -> bool {
        if !self.doc.blocks.is_empty() {
            return false;
        }
        self.edit()
            .blocks
            .push(Block::new(BlockKind::Paragraph(Text::default())).into());
        true
    }

    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }
}

impl std::ops::Deref for Tracked {
    type Target = Doc;

    fn deref(&self) -> &Doc {
        &self.doc
    }
}

/// A markdown document as its editors share it.
pub struct Document {
    pub(crate) doc: Tracked,
    /// Which form the document is in. In [`Mode::Source`] `doc` is one fenced
    /// block holding the markdown.
    pub(crate) mode: Mode,
    /// The document as markdown and as blocks. In [`Mode::Blocks`] it is kept
    /// up with `doc` as each change is handed back; in [`Mode::Source`] it
    /// stands where the last switch left it, and catches up with the source at
    /// the next. Every editor on the document holds it too.
    pub(crate) synced: Rc<RefCell<Synced>>,
    /// The dialect this document is read and written in — the app's own marks,
    /// taken once at construction. One document, one spelling: a document that
    /// changed dialect between a read and a write would rewrite itself.
    pub(crate) marks: markdown::Marks,
    /// Comment ranges, in positions of `doc`, mapped through every edit and
    /// snapshotted with the document. A [`SourceEdit`] does not map them.
    pub(crate) anchors: Vec<Anchor>,
    pub(crate) history: History,
    /// The markdown as of `revision`: [`Self::source`] as the last change
    /// left it, short of an IME composition under way.
    reported: String,
    revision: u64,
}

/// A replacement in a document's markdown: bytes `range` of the text give way
/// to `text`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceEdit {
    pub range: Range<usize>,
    pub text: String,
}

impl SourceEdit {
    pub fn new(range: Range<usize>, text: impl Into<String>) -> Self {
        Self {
            range,
            text: text.into(),
        }
    }

    /// The one replacement that turns `before` into `after`, leaving out what
    /// they share at either end. `None` when they are equal.
    pub fn between(before: &str, after: &str) -> Option<Self> {
        let edit = ui::input::Edit::between(before, after);
        (edit.start != edit.old_end || edit.start != edit.new_end).then(|| Self {
            range: edit.start..edit.old_end,
            text: after[edit.start..edit.new_end].to_owned(),
        })
    }

    /// Make the replacement in `text`. `false`, with `text` untouched, when
    /// `range` is not a range of character boundaries in it.
    pub fn apply(&self, text: &mut String) -> bool {
        let Range { start, end } = self.range;
        let fits = start <= end
            && end <= text.len()
            && text.is_char_boundary(start)
            && text.is_char_boundary(end);
        if fits {
            text.replace_range(start..end, &self.text);
        }
        fits
    }

    /// Whether it leaves the text as it was.
    fn is_empty(&self) -> bool {
        self.range.is_empty() && self.text.is_empty()
    }
}

/// Why [`Document::apply`] refused edits. Nothing was changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApplyError {
    /// The edits were for revision `given` of the markdown, and the document
    /// is at `current`.
    Stale { given: u64, current: u64 },
    /// Edit `index`'s range is not a range of character boundaries in the
    /// text the edits before it leave.
    OutOfBounds { index: usize },
}

impl fmt::Display for ApplyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stale { given, current } => write!(
                f,
                "edits for revision {given}, and the document is at revision {current}"
            ),
            Self::OutOfBounds { index } => write!(f, "edit {index} falls outside the text"),
        }
    }
}

impl std::error::Error for ApplyError {}

/// A document changed under its editors. Every editor on it but the one that
/// changed it takes the new snapshot.
pub struct DocumentEvent {
    /// The editor the change came from; `None` for a change made on the
    /// document itself.
    pub(crate) by: Option<EntityId>,
    pub(crate) change: Change,
    /// The revision of the markdown `edits` apply to. With edits the document
    /// is at the next revision after the change; with none it stays at this
    /// one.
    pub revision: u64,
    /// What the change did to the markdown, in the order the replacements
    /// apply, each to the text the one before it left. Empty when the markdown
    /// did not change, and while an IME composition is under way: the
    /// composed text arrives with the change that commits it.
    pub edits: Vec<SourceEdit>,
}

impl DocumentEvent {
    /// Whether the text changed: not an IME composition still under way, and
    /// not only the anchors.
    pub fn edited(&self) -> bool {
        matches!(self.change, Change::Edited(_) | Change::Replaced)
    }
}

/// What a [`DocumentEvent`] did to positions in the document.
pub(crate) enum Change {
    /// An edit, through these steps — what a caret elsewhere is carried
    /// through.
    Edited(Rc<[Delta]>),
    /// The document was put back whole — an undo, a switch of form — and
    /// leaves no step to carry a caret through.
    Replaced,
    /// An IME composition moved the text; nothing is committed yet.
    Composing,
    /// [`Document::reload`] read the text again from what it was saved as.
    Reloaded,
    /// Only the anchors moved.
    Anchors,
}

impl EventEmitter<DocumentEvent> for Document {}

impl Document {
    pub fn new(source: &str, cx: &mut Context<Self>) -> Self {
        let marks = cx.marks();
        let synced = Synced::new(source, &marks);
        let mut doc = Tracked::new(synced.doc().clone());
        doc.ensure_block();
        let mut document = Self {
            doc,
            mode: Mode::default(),
            synced: Rc::new(RefCell::new(synced)),
            marks,
            anchors: Vec::new(),
            history: History::default(),
            reported: String::new(),
            revision: 0,
        };
        document.reported = document.source();
        document
    }

    /// How many undo steps to keep; [`crate::DEFAULT_UNDO_LIMIT`] until set. A
    /// run of typing coalesces into one step.
    pub fn with_undo_limit(mut self, limit: usize) -> Self {
        self.history = History::with_limit(limit);
        self
    }

    /// Read and write this document with marks of its own, rather than the ones
    /// [`markdown::AppExt::set_marks`] installed. For an app whose documents do
    /// not all speak the same dialect.
    pub fn with_marks(mut self, marks: markdown::Marks) -> Self {
        let source = self.source();
        self.marks = marks;
        let synced = Synced::new(source, &self.marks);
        self.doc.share(synced.doc().clone());
        self.doc.ensure_block();
        *self.synced.borrow_mut() = synced;
        self.reported = self.source();
        self
    }

    /// Open in [`Mode::Source`] rather than on the document — an app whose
    /// document is a markdown file first. Nothing is recorded: this is where
    /// the document starts, not a switch to step back over.
    pub fn with_mode(mut self, mode: Mode) -> Self {
        if mode != self.mode {
            switch(
                &mut self.doc,
                &mut self.synced.borrow_mut(),
                &mut self.anchors,
                mode,
                Default::default(),
            );
            self.mode = mode;
            self.reported = self.source();
        }
        self
    }

    /// The document as markdown — see [`crate::Editor::source`].
    pub fn source(&self) -> String {
        crate::editor::mode::source(&self.doc, self.mode, &self.synced)
    }

    /// Which form the document is being edited in.
    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn doc(&self) -> &Doc {
        &self.doc
    }

    /// How many changes to its markdown the document has reported, counted
    /// from 0 at construction: the revision [`DocumentEvent::revision`] and
    /// [`Self::apply`] name. While an IME composition is under way
    /// [`Self::source`] holds the composed text and this revision does not.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Make `edits` in the markdown at `revision`, in order, each in the text
    /// the one before it left — the form [`DocumentEvent::edits`] reports.
    ///
    /// One undo step. Every editor's caret and selection, and the anchors,
    /// are carried through it as through an edit typed. Refused, with nothing
    /// changed, when `revision` is not [`Self::revision`] or a range does not
    /// fit the text.
    pub fn apply(
        &mut self,
        revision: u64,
        edits: &[SourceEdit],
        cx: &mut Context<Self>,
    ) -> Result<(), ApplyError> {
        if revision != self.revision {
            return Err(ApplyError::Stale {
                given: revision,
                current: self.revision,
            });
        }
        let mut target = self.reported.clone();
        for (index, edit) in edits.iter().enumerate() {
            if !edit.apply(&mut target) {
                return Err(ApplyError::OutOfBounds { index });
            }
        }
        if target == self.reported {
            return Ok(());
        }
        let edits: Vec<SourceEdit> = edits
            .iter()
            .filter(|edit| !edit.is_empty())
            .cloned()
            .collect();
        let start = edits.first().map_or(0, |edit| edit.range.start);
        let (old, anchors) = (self.doc.shared(), self.anchors.clone());
        let (caret, deltas) = match self.mode {
            Mode::Source => {
                let code = |offset: usize| Cursor::new(0, Part::Code, offset);
                // A composition under way holds text the edits were not made
                // against.
                let (current, composing) = (
                    source_of(&self.doc).len(),
                    source_of(&self.doc) != self.reported,
                );
                let mut splice = |range: Range<usize>, text: &str| {
                    Delta::Spliced(self.doc.edit().replace(
                        Selection::new(code(range.start), code(range.end)),
                        Text::plain(text),
                    ))
                };
                let deltas = if !composing {
                    edits
                        .iter()
                        .map(|edit| splice(edit.range.clone(), &edit.text))
                        .collect()
                } else {
                    vec![splice(0..current, &target)]
                };
                (code(start).clamp(&old), deltas)
            }
            Mode::Blocks => {
                let mut synced = self.synced.borrow_mut();
                synced.set_doc(old.clone());
                let caret = synced.cursors(&[start])[0].unwrap_or_default();
                synced.set_text(&target);
                self.doc.share(synced.doc().clone());
                drop(synced);
                self.doc.ensure_block();
                (caret, Delta::between(&old, &self.doc))
            }
        };
        for delta in &deltas {
            for anchor in &mut self.anchors {
                anchor.map(delta);
            }
        }
        self.history
            .record(false, self.mode, old, Selection::at(caret), &anchors);
        self.reported = target;
        self.report(None, Change::Edited(deltas.into()), edits, cx);
        cx.notify();
        Ok(())
    }

    /// Read the document again from `source`, in the form it is in. The undo
    /// stack and the anchors go with the old text.
    pub fn reload(&mut self, source: &str, cx: &mut Context<Self>) {
        let synced = Synced::new(source, &self.marks);
        self.doc.share(synced.doc().clone());
        self.doc.ensure_block();
        *self.synced.borrow_mut() = synced;
        self.anchors.clear();
        if self.mode == Mode::Source {
            switch(
                &mut self.doc,
                &mut self.synced.borrow_mut(),
                &mut self.anchors,
                Mode::Source,
                Cursor::default(),
            );
        }
        self.history.clear();
        self.changed(None, Change::Reloaded, cx);
        cx.notify();
    }

    /// The comment ranges, mapped up to date with the document.
    ///
    /// A range that reads [`Anchor::detached`] lost the words it pointed at.
    /// It is kept rather than dropped, because whether that means "outdated" or
    /// "resolved" is the app's question.
    pub fn anchors(&self) -> &[Anchor] {
        &self.anchors
    }

    /// Hand over the whole list — the app keeps the threads, this keeps their
    /// ranges. One entry point rather than add/remove/update, since the app is
    /// already holding the list that decides all three.
    ///
    /// Ranges are positions in [`Self::doc`] as it stands: the source fence in
    /// [`Mode::Source`], the blocks otherwise.
    pub fn set_anchors(&mut self, anchors: Vec<Anchor>, cx: &mut Context<Self>) {
        self.anchors = anchors;
        self.changed(None, Change::Anchors, cx);
        cx.notify();
    }

    /// The markdown to save, and where each anchor's ends land in it, in byte
    /// offsets, in the order of [`Self::anchors`]. A range with an end the
    /// markdown has no place for comes out `None`.
    ///
    /// The string is [`Self::source`] but for whitespace a placed end keeps
    /// from being trailing; the ranges index this string, so it is the one to
    /// write beside them.
    pub fn source_with_anchors(&self) -> (String, SourceRanges) {
        let ends: Vec<_> = self
            .anchors
            .iter()
            .flat_map(|anchor| {
                let (start, end) = anchor.range.ordered();
                [start, end]
            })
            .collect();
        let (source, offsets) = match self.mode {
            Mode::Blocks => {
                let mut synced = self.synced.borrow_mut();
                synced.set_doc(self.doc.shared());
                let offsets = synced.offsets(&ends);
                (synced.text().to_owned(), offsets)
            }
            Mode::Source => {
                let source = source_of(&self.doc).to_string();
                let offsets = ends
                    .iter()
                    .map(|at| (at.offset <= source.len()).then_some(at.offset))
                    .collect();
                (source, offsets)
            }
        };
        let ranges = self
            .anchors
            .iter()
            .enumerate()
            .map(|(ix, anchor)| {
                let range = offsets[2 * ix].zip(offsets[2 * ix + 1]);
                (anchor.id, range.map(|(start, end)| start..end))
            })
            .collect();
        (source, ranges)
    }

    /// [`Self::set_anchors`] with ranges given in byte offsets into `source`,
    /// the markdown the document was read from. A range with an end the
    /// document has no place for comes in detached.
    pub fn set_source_anchors(
        &mut self,
        source: &str,
        anchors: Vec<SourceAnchor>,
        cx: &mut Context<Self>,
    ) {
        let offsets: Vec<usize> = anchors
            .iter()
            .flat_map(|anchor| [anchor.range.start, anchor.range.end])
            .collect();
        let ends: Vec<Option<Cursor>> = match self.mode {
            Mode::Blocks => markdown::parse_at_many(source, &offsets, &self.marks).1,
            Mode::Source => offsets
                .iter()
                .map(|offset| {
                    (*offset <= source.len()).then(|| Cursor::new(0, Part::Code, *offset))
                })
                .collect(),
        };
        self.anchors = anchors
            .into_iter()
            .enumerate()
            .map(|(ix, anchor)| {
                let range = match (ends[2 * ix], ends[2 * ix + 1]) {
                    (Some(start), Some(end)) => Selection::new(start, end),
                    (surviving, other) => Selection::at(surviving.or(other).unwrap_or_default()),
                };
                Anchor {
                    id: anchor.id,
                    range: range.clamp(&self.doc),
                    state: anchor.state,
                    actionable: anchor.actionable,
                }
            })
            .collect();
        self.changed(None, Change::Anchors, cx);
        cx.notify();
    }

    /// Tell every editor on the document what `change` did, with what it did
    /// to the markdown.
    pub(crate) fn changed(&mut self, by: Option<EntityId>, change: Change, cx: &mut Context<Self>) {
        self.report(by, change, Vec::new(), cx);
    }

    /// [`Self::changed`], for a change that made `edits` in the markdown
    /// already taken into `reported`. What else the change did to it follows
    /// them.
    fn report(
        &mut self,
        by: Option<EntityId>,
        change: Change,
        mut edits: Vec<SourceEdit>,
        cx: &mut Context<Self>,
    ) {
        if !matches!(change, Change::Composing | Change::Anchors) {
            let edit = match self.mode {
                Mode::Blocks => {
                    let mut synced = self.synced.borrow_mut();
                    synced.set_doc(self.doc.shared());
                    SourceEdit::between(&self.reported, synced.text())
                }
                Mode::Source => SourceEdit::between(&self.reported, source_of(&self.doc)),
            };
            if let Some(edit) = edit {
                edit.apply(&mut self.reported);
                edits.push(edit);
            }
        }
        let revision = self.revision;
        if !edits.is_empty() {
            self.revision += 1;
        }
        cx.emit(DocumentEvent {
            by,
            change,
            revision,
            edits,
        });
    }
}
