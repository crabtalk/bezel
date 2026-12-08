//! Positions that outlive the edits under them.
//!
//! A comment or a highlight is anchored to a range of text, and that range has
//! to move when the text around it does. What it *says* — a thread's replies,
//! a highlight's note, who made either — is the app's, the way a link preview
//! is. What is here is the range, its wash, and what keeps it over the same
//! words.
//!
//! A range is a position in the document's blocks, which a
//! [`crate::SourceEdit`] does not map. [`crate::History`] snapshots the anchors
//! with the document, and a step back restores them.
//!
//! Mapping follows the **left-sticky** rule the marks already follow
//! (`markdown::Text::insert`): text typed at the end of a range joins it, text
//! typed at the start does not. Both ends take the same arithmetic, so there is
//! no bias to pick per end and no second rule to keep in step with the first.

use std::ops::Range;

use markdown::{Annotation, Cursor, Doc, Part, Selection, Splice};

/// The app's key for a comment or a highlight. Opaque — nothing here looks
/// inside one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AnchorId(pub u64);

/// Each anchor's range in byte offsets into the markdown, `None` where the
/// markdown has no place for an end.
pub type SourceRanges = Vec<(AnchorId, Option<Range<usize>>)>;

/// A range in the document, and which wash it paints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anchor {
    pub id: AnchorId,
    pub range: Selection,
    pub state: Annotation,
    /// Whether a press on it does something the app answers. The pointer is a
    /// hand over an actionable anchor and an I-beam over any other text.
    pub actionable: bool,
}

/// An anchor as [`crate::Document::set_source_anchors`] takes it: its range in
/// byte offsets into the markdown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceAnchor {
    pub id: AnchorId,
    pub range: Range<usize>,
    pub state: Annotation,
    pub actionable: bool,
}

impl Anchor {
    pub fn new(id: AnchorId, range: Selection) -> Self {
        Self {
            id,
            range,
            state: Annotation::default(),
            actionable: false,
        }
    }

    /// Whether the words this pointed at are gone.
    ///
    /// Detached rather than dropped: whether that reads as "outdated" or as
    /// "resolved" is the app's call, and deleting it here would take the choice
    /// away.
    pub fn detached(&self) -> bool {
        self.range.is_collapsed()
    }

    pub(crate) fn map(&mut self, delta: &Delta) {
        let (start, end) = self.range.ordered();
        self.range = match (delta.cursor(start), delta.cursor(end)) {
            (Some(start), Some(end)) => Selection::new(start.min(end), start.max(end)),
            (surviving, other) => Selection::at(surviving.or(other).unwrap_or_default()),
        };
    }
}

/// What one step of a mutation did to the positions in a document.
///
/// Every path through [`crate::Editor::edit`] hands back a list of these, empty
/// for an edit that moved nothing — so a block operation added later does not
/// compile until it says what it did. Silent is the one thing it must not be:
/// an anchor mapped through the wrong shift points at the wrong words and
/// nothing complains.
pub(crate) enum Delta {
    CellsMoved {
        block: usize,
        from: crate::editor::Line,
        to: usize,
    },
    /// Text went in, out, or both.
    Spliced(Splice),
    /// A run of blocks left `at`, and arrived at `to` unless it went away.
    Moved { at: Range<usize>, to: Option<usize> },
    /// Blocks appeared at `at`, pushing everything from there down.
    Opened { at: usize, count: usize },
    /// A row or a column appeared in table `block`, pushing the cells from
    /// there on.
    Cells {
        block: usize,
        row: Option<usize>,
        column: Option<usize>,
    },
    /// A row or a column left table `block`, taking what was in it and
    /// pulling the cells after it back.
    CellsRemoved {
        block: usize,
        row: Option<usize>,
        column: Option<usize>,
    },
}

impl Delta {
    /// The steps from `old` to `new`, a document whose blocks are `old`'s
    /// with one run of them replaced. A run replaced by as many blocks with
    /// the same parts is a splice of each text that changed, from the first
    /// byte that differs to the last; any other run is one splice over it
    /// whole, leaving positions inside it at the end of what replaced it.
    pub(crate) fn between(old: &Doc, new: &Doc) -> Vec<Self> {
        let (was, now) = (&old.blocks, &new.blocks);
        let p = was.iter().zip(now).take_while(|(a, b)| a == b).count();
        let room = was.len().min(now.len()) - p;
        let q = was
            .iter()
            .rev()
            .zip(now.iter().rev())
            .take(room)
            .take_while(|(a, b)| a == b)
            .count();
        let (gone, came) = (p..was.len() - q, p..now.len() - q);
        if gone.is_empty() {
            return match came.is_empty() {
                true => Vec::new(),
                false => vec![Self::Opened {
                    at: p,
                    count: came.len(),
                }],
            };
        }
        if gone.len() == came.len() && gone.clone().all(|ix| was[ix].parts() == now[ix].parts()) {
            return gone
                .flat_map(|ix| {
                    was[ix].parts().into_iter().filter_map(move |part| {
                        let (before, after) =
                            (&was[ix].text_at(part)?.text, &now[ix].text_at(part)?.text);
                        let edit = ui::input::Edit::between(before, after);
                        (edit.start != edit.old_end || edit.start != edit.new_end).then(|| {
                            Self::Spliced(Splice {
                                removed: Selection::new(
                                    Cursor::new(ix, part, edit.start),
                                    Cursor::new(ix, part, edit.old_end),
                                ),
                                caret: Cursor::new(ix, part, edit.new_end),
                                blocks: 0,
                            })
                        })
                    })
                })
                .collect();
        }
        let end_of = |ix: usize| {
            let part = now[ix].parts().last().copied().unwrap_or_default();
            let offset = now[ix].text_at(part).map_or(0, |text| text.text.len());
            Cursor::new(ix, part, offset)
        };
        let caret = if !came.is_empty() {
            end_of(came.end - 1)
        } else if p < now.len() {
            Cursor::new(p, Part::default(), 0).clamp(new)
        } else {
            p.checked_sub(1).map(end_of).unwrap_or_default()
        };
        // Past every part and offset of the run's last block.
        let last = Part::Cell {
            row: usize::MAX,
            column: usize::MAX,
        };
        vec![Self::Spliced(Splice {
            removed: Selection::new(
                Cursor::new(p, Part::default(), 0),
                Cursor::new(gone.end - 1, last, usize::MAX),
            ),
            caret,
            blocks: came.len() as isize - gone.len() as isize,
        })]
    }

    /// Where `at` ends up, and `None` when the block under it went away.
    pub(crate) fn cursor(&self, at: Cursor) -> Option<Cursor> {
        match self {
            Self::CellsMoved { block, from, to } => {
                let mut at = at;
                if at.block == *block
                    && let Part::Cell { row, column } = &mut at.part
                {
                    let (index, from) = match from {
                        crate::editor::Line::Row(from) => (row, *from),
                        crate::editor::Line::Column(from) => (column, *from),
                    };
                    *index = if *index == from {
                        *to
                    } else if from < *index && *index <= *to {
                        *index - 1
                    } else if *to <= *index && *index < from {
                        *index + 1
                    } else {
                        *index
                    };
                }
                Some(at)
            }
            Self::Spliced(splice) => {
                let (start, end) = splice.removed.ordered();
                if at < start {
                    return Some(at);
                }
                // Inside what went, the seam is the only place left to be.
                if at <= end {
                    return Some(splice.caret);
                }
                // Past it in the same text, the seam moved by what replaced it;
                // further down the document, only the block count moved.
                if at.block == end.block && at.part == end.part {
                    return Some(Cursor {
                        offset: splice.caret.offset + (at.offset - end.offset),
                        ..splice.caret
                    });
                }
                Some(Cursor {
                    block: at.block.checked_add_signed(splice.blocks)?,
                    ..at
                })
            }
            Self::Moved { at: span, to } => {
                if span.contains(&at.block) {
                    return Some(Cursor {
                        block: (*to)? + (at.block - span.start),
                        ..at
                    });
                }
                // Drained before it was put back, and `to` is already counted
                // against the hole that left — so this is too.
                let pulled = if at.block >= span.end {
                    at.block - span.len()
                } else {
                    at.block
                };
                let block = match to {
                    Some(to) if pulled >= *to => pulled + span.len(),
                    _ => pulled,
                };
                Some(Cursor { block, ..at })
            }
            Self::Cells { block, row, column } => Some(match at.part {
                Part::Cell { row: r, column: c } if at.block == *block => {
                    let past = |line: usize, opened: Option<usize>| {
                        line + usize::from(opened.is_some_and(|opened| line >= opened))
                    };
                    Cursor {
                        part: Part::Cell {
                            row: past(r, *row),
                            column: past(c, *column),
                        },
                        ..at
                    }
                }
                _ => at,
            }),
            Self::CellsRemoved { block, row, column } => match at.part {
                Part::Cell { row: r, column: c } if at.block == *block => {
                    if Some(r) == *row || Some(c) == *column {
                        return None;
                    }
                    let past = |line: usize, removed: Option<usize>| {
                        line - usize::from(removed.is_some_and(|removed| line > removed))
                    };
                    Some(Cursor {
                        part: Part::Cell {
                            row: past(r, *row),
                            column: past(c, *column),
                        },
                        ..at
                    })
                }
                _ => Some(at),
            },
            Self::Opened { at: opened, count } => Some(Cursor {
                block: if at.block >= *opened {
                    at.block + count
                } else {
                    at.block
                },
                ..at
            }),
        }
    }
}
