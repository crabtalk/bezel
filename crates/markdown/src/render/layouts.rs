//! Hit-testing and caret geometry over the rows a frame painted.

use super::*;
use std::time::Duration;

/// How fast a fence scrolls sideways under a selection held past its side: half
/// the distance past the edge every 16ms, and no more than 48px in that time.
const FENCE_SCROLL_TICK: Duration = Duration::from_millis(16);
const FENCE_SCROLL_MAX: f32 = 48.0;
/// The most time one step may travel for, however late it ran.
const FENCE_SCROLL_LATE: Duration = Duration::from_millis(50);

/// Where each block's text landed, recorded as it painted.
///
/// A caret has to be placeable by pointer, and only paint knows where a glyph
/// ended up. An editor hands one of these in, the renderer fills it, and the
/// next click resolves against it. Read-only callers pass nothing and pay
/// nothing.
#[derive(Clone, Default)]
pub struct BlockLayouts(Rc<RefCell<Frames>>);

#[derive(Default)]
pub(super) struct Frames {
    texts: Vec<Painted>,
    rows: Vec<PaintedRow>,
    /// Each block's whole box, which a text layout does not give: a rule and
    /// an image hold no text at all, and a gutter handle still has to find them.
    blocks: Vec<(usize, Bounds<Pixels>)>,
    /// A fenced block's language label, which a host may want to hang a
    /// picker on.
    languages: Vec<(usize, Bounds<Pixels>)>,
    /// An image block's picture, which is not its block: the block runs the
    /// full column and carries the caption, and a resize handle belongs on the
    /// edge of the picture itself.
    pictures: Vec<(usize, Bounds<Pixels>)>,
    /// A fence that scrolls sideways, and its scroller.
    fences: Vec<(usize, gpui::ScrollHandle)>,
    /// A painted block that can be resized: a painted fence, or a card
    /// [`crate::Form::Embed`] spells.
    painted: Vec<(usize, Bounds<Pixels>)>,
    /// A task block's checkbox, which is not its marker column: the column is
    /// gutter either side of the box, and a click there places a caret.
    checkboxes: Vec<(usize, Bounds<Pixels>)>,
    /// A table cell's box, padding included.
    cells: Vec<(usize, Part, Bounds<Pixels>)>,
    /// Each table's sideways scroller.
    tables: Vec<(usize, gpui::ScrollHandle)>,
    /// Kept across frames: [`Self::clear`] leaves it.
    heights: Heights,
    /// Kept across frames until the column has shown it.
    reveal: Option<Reveal>,
    /// Kept across frames: [`Self::clear`] leaves it.
    placed: Option<Placed>,
    /// Each block as [`BlockLayouts::hashes`] last hashed it, and its hash.
    /// Kept across frames: [`Self::clear`] leaves it.
    hashes: Vec<(SharedBlock, u64)>,
}

impl Frames {
    fn table_view(&self, ix: usize) -> Option<Bounds<Pixels>> {
        self.tables
            .iter()
            .find(|(block, _)| *block == ix)
            .map(|(_, scroll)| scroll.bounds())
    }
}

/// Where the column put each of its items, built or not.
struct Placed {
    /// The column's top left, in window coordinates.
    origin: Point<Pixels>,
    /// Each item's top, from the column's top.
    tops: Vec<Pixels>,
    item_of: super::column::ItemOf,
}

/// Where [`BlockLayouts::reveal_with`] puts a range that is not showing. A
/// range already showing does not move either way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RevealMode {
    /// In the middle of the view.
    #[default]
    Center,
    /// The least scroll that shows it, 16px in from the edge it came in
    /// over. Taller than the view, its top shows.
    Nearest,
}

/// The room [`RevealMode::Nearest`] leaves between a range and the view's
/// edge, in pixels.
pub(super) const REVEAL_MARGIN: f32 = 16.0;

/// A range waiting to be scrolled into view.
#[derive(Clone, Copy)]
pub(super) struct Reveal {
    pub(super) range: Selection,
    pub(super) mode: RevealMode,
    /// Frames it has scrolled in.
    pub(super) tries: u8,
    /// Whether any of them moved the document.
    pub(super) scrolled: bool,
    /// Where the column item holding it was placed last frame, in window
    /// coordinates. `None` before it has been built.
    pub(super) top: Option<Pixels>,
}

/// Block heights kept across frames, so a block off-screen is placed without
/// being built.
#[derive(Default)]
pub(super) struct Heights {
    /// A block's height by [`block_key`], as last measured at whatever width
    /// the column had then.
    by_key: HashMap<u64, Pixels>,
    /// The height last measured at each column index, whatever block was
    /// there.
    by_index: Vec<Option<Pixels>>,
}

/// One shaped run and the slice of its part it covers.
///
/// A paragraph is one entry over all of its text; a code block is one entry per
/// line. The range is what lets both resolve a click the same way — the layout
/// answers in its own coordinates and the base puts the answer back into the
/// part's.
pub(super) struct Painted {
    block: usize,
    part: Part,
    range: Range<usize>,
    layout: TextLayout,
    shown: Shown,
}

pub(super) struct PaintedRow {
    painted: usize,
    block: usize,
    part: Part,
    range: Range<usize>,
    bounds: Bounds<Pixels>,
    /// Where its line starts in the painted text's [`Shown`] offsets.
    line_start: usize,
    wrapped_row: usize,
    /// Whether it ends at a soft wrap rather than at the end of its line.
    wraps: bool,
}

impl BlockLayouts {
    /// The position under `point`.
    ///
    /// Falls back to the nearest text vertically, so clicking the margin
    /// beside a line — or below the last one — still lands somewhere useful
    /// rather than doing nothing.
    pub fn hit(&self, point: Point<Pixels>) -> Option<(Cursor, Affinity)> {
        let frames = self.0.borrow();
        if let Some(row) = frames.rows.iter().find(|row| row.bounds.contains(&point)) {
            return cursor_in_row(&frames, row, point.x);
        }
        frames
            .rows
            .iter()
            .min_by_key(|row| {
                let bounds = row.bounds;
                let above = (bounds.origin.y - point.y).abs();
                let below = (bounds.origin.y + bounds.size.height - point.y).abs();
                f32::from(above.min(below)) as i64
            })
            .and_then(|row| cursor_in_row(&frames, row, point.x))
    }

    /// Scroll the fence a selection drag is held beside, when `pointer` is
    /// level with it and past its left or right edge, for the time `since` the
    /// last step. `None` is a drag's first step. Answers whether it moved; a
    /// fence already at its end in that direction does not.
    pub fn scroll_fence(&self, pointer: Point<Pixels>, since: Option<Duration>) -> bool {
        let frames = self.0.borrow();
        let Some(scroll) = frames
            .fences
            .iter()
            .map(|(_, scroll)| scroll)
            .find(|scroll| {
                let bounds = scroll.bounds();
                bounds.top() <= pointer.y && pointer.y < bounds.bottom()
            })
        else {
            return false;
        };
        let bounds = scroll.bounds();
        let past = if pointer.x < bounds.left() {
            pointer.x - bounds.left()
        } else if pointer.x > bounds.right() {
            pointer.x - bounds.right()
        } else {
            return false;
        };
        let elapsed = since.map_or(FENCE_SCROLL_TICK, |since| since.min(FENCE_SCROLL_LATE));
        let ticks = elapsed.as_secs_f32() / FENCE_SCROLL_TICK.as_secs_f32();
        let step = (f32::from(past) / 2.0).clamp(-FENCE_SCROLL_MAX, FENCE_SCROLL_MAX) * ticks;
        let offset = scroll.offset();
        let x = (offset.x - px(step)).clamp(-scroll.max_offset().x, px(0.0));
        if x == offset.x {
            return false;
        }
        scroll.set_offset(point(x, offset.y));
        true
    }

    /// Where a position painted last frame, on the row `affinity` names at a
    /// soft wrap, and how tall its line is.
    ///
    /// Vertical motion is geometry rather than arithmetic on line numbers, so
    /// a wrapped row and a hard newline are the same case and neither needs
    /// counting — the rule `ui::TextField` arrived at.
    pub fn position(&self, at: Cursor, affinity: Affinity) -> Option<(Point<Pixels>, Pixels)> {
        let frames = self.0.borrow();
        let painted = frames.texts.iter().find(|painted| {
            painted.block == at.block
                && painted.part == at.part
                && painted.range.start <= at.offset
                && at.offset <= painted.range.end
        })?;
        let point = caret_position(
            &painted.layout,
            painted.shown.at(at.offset - painted.range.start),
            affinity,
        )?;
        Some((point, painted.layout.line_height()))
    }

    /// The start of the painted row holding `at`.
    pub fn row_start(&self, at: Cursor, affinity: Affinity) -> Option<Cursor> {
        let frames = self.0.borrow();
        let row = row_of(&frames, at, affinity)?;
        Some(Cursor::new(row.block, row.part, row.range.start))
    }

    /// The end of the painted row holding `at`, and the affinity that keeps a
    /// caret there on that row.
    pub fn row_end(&self, at: Cursor, affinity: Affinity) -> Option<(Cursor, Affinity)> {
        let frames = self.0.borrow();
        let row = row_of(&frames, at, affinity)?;
        Some((
            Cursor::new(row.block, row.part, row.range.end),
            end_affinity(row),
        ))
    }

    /// Whether `at` is a soft wrap last frame: the end of one painted row and
    /// the start of the next.
    pub fn wraps_at(&self, at: Cursor) -> bool {
        self.0.borrow().rows.iter().any(|row| {
            row.wraps && row.block == at.block && row.part == at.part && row.range.end == at.offset
        })
    }

    /// The painted rows of a range, in document order — what a bar centred over
    /// a selection is placed against, and what a highlight of a caller's own is
    /// drawn from.
    ///
    /// One rect per visual row rather than one box: a selection that wraps or
    /// crosses blocks has no single box, and a caller given one would paint
    /// over the gaps.
    pub fn rects(&self, selection: Selection) -> Vec<Bounds<Pixels>> {
        let (start, end) = selection.ordered();
        self.0
            .borrow()
            .texts
            .iter()
            .filter_map(|painted| {
                let here = Cursor::new(painted.block, painted.part, 0);
                let (from, to) = (
                    Cursor::new(start.block, start.part, 0),
                    Cursor::new(end.block, end.part, 0),
                );
                if here < from || here > to {
                    return None;
                }
                // The offsets only matter at the two ends: in between, the
                // whole of the text is covered.
                let len = painted.range.len();
                let first = if here == from { start.offset } else { 0 };
                let last = if here == to { end.offset } else { usize::MAX };
                let range = first.saturating_sub(painted.range.start).min(len)
                    ..last.saturating_sub(painted.range.start).min(len);
                let range = painted.shown.range(&range);
                (range.start < range.end).then(|| range_rects(&painted.layout, &range, 0.0, 0.0))
            })
            .flatten()
            .collect()
    }

    /// The position one painted row above or below `at` nearest `x`. Walks
    /// the recorded runs in paint order — which is document order.
    ///
    /// Not a hit test: the gap between blocks belongs to no run, so a probe
    /// there answers with whichever run is nearest — and at a boundary that is
    /// the block being *left*, whose bottom edge is zero pixels away while the
    /// next block's top is a whole gap.
    pub fn step_row(
        &self,
        at: Cursor,
        affinity: Affinity,
        x: Pixels,
        down: bool,
    ) -> Option<(Cursor, Affinity)> {
        let frames = self.0.borrow();
        let row = row_of(&frames, at, affinity)?;
        let ix = frames.rows.iter().position(|r| std::ptr::eq(r, row))?;
        let next = match down {
            true => frames.rows.get(ix + 1)?,
            false => frames.rows.get(ix.checked_sub(1)?)?,
        };
        cursor_in_row(&frames, next, x)
    }

    /// Whether `point` is inside painted text.
    ///
    /// [`Self::hit`] answers with the nearest run wherever it is asked, which
    /// is what a click wants and what a *pointer* must not have: an I-beam
    /// belongs where a caret would land, not everywhere an editor's box
    /// reaches.
    pub fn over_text(&self, point: Point<Pixels>) -> bool {
        self.0
            .borrow()
            .texts
            .iter()
            .any(|painted| painted.layout.bounds().contains(&point))
    }

    /// The block under `point`, for a gutter handle and a drop target.
    pub fn block_at(&self, point: Point<Pixels>) -> Option<usize> {
        let blocks = &self.0.borrow().blocks;
        blocks
            .iter()
            .find(|(_, bounds)| bounds.contains(&point))
            .or_else(|| {
                blocks.iter().min_by_key(|(_, bounds)| {
                    let above = (bounds.origin.y - point.y).abs();
                    let below = (bounds.origin.y + bounds.size.height - point.y).abs();
                    f32::from(above.min(below)) as i64
                })
            })
            .map(|(ix, _)| *ix)
    }

    /// Where a block's first painted row sits, and how tall that row is — what
    /// a mark in the gutter has to line up with.
    ///
    /// [`Self::block_bounds`] is not that: it spans every row the block holds,
    /// and a heading's single row is taller than a paragraph's, so anything
    /// placed from the top of the box rides above the text it points at.
    /// `None` for a block that paints no text at all, a rule being the one
    /// that does.
    pub fn first_row(&self, ix: usize) -> Option<(Pixels, Pixels)> {
        let texts = &self.0.borrow().texts;
        let painted = texts.iter().find(|painted| painted.block == ix)?;
        Some((
            painted.layout.bounds().origin.y,
            painted.layout.line_height(),
        ))
    }

    /// Where a block painted last frame, in window coordinates.
    pub fn block_bounds(&self, ix: usize) -> Option<Bounds<Pixels>> {
        self.0
            .borrow()
            .blocks
            .iter()
            .find(|(block, _)| *block == ix)
            .map(|(_, bounds)| *bounds)
    }

    /// Where a fenced block's language label painted — the box a host hangs its
    /// picker on. Recorded rather than derived: the word's width is the text
    /// system's answer, and padding arithmetic would be wrong the first time
    /// any of it changed.
    pub fn language_bounds(&self, ix: usize) -> Option<Bounds<Pixels>> {
        self.0
            .borrow()
            .languages
            .iter()
            .find(|(block, _)| *block == ix)
            .map(|(_, bounds)| *bounds)
    }

    /// Where a resizable painted block painted last frame — a painted fence,
    /// or an embed card — and `None` for any other block.
    pub fn painted_bounds(&self, ix: usize) -> Option<Bounds<Pixels>> {
        self.0
            .borrow()
            .painted
            .iter()
            .find(|(at, _)| *at == ix)
            .map(|(_, bounds)| *bounds)
    }

    /// Where an image block's picture painted, which
    /// [`BlockLayouts::block_bounds`] does not give: that box spans the column
    /// and takes in the caption, so a handle placed from it sits off the edge
    /// of any picture narrower than the page.
    pub fn picture_bounds(&self, ix: usize) -> Option<Bounds<Pixels>> {
        self.0
            .borrow()
            .pictures
            .iter()
            .find(|(block, _)| *block == ix)
            .map(|(_, bounds)| *bounds)
    }

    /// Where a task block's checkbox painted, which is the box itself and not
    /// the marker column it sits in — a press outside it is a press on the
    /// gutter, and belongs to whatever handles one.
    pub fn checkbox_bounds(&self, ix: usize) -> Option<Bounds<Pixels>> {
        self.0
            .borrow()
            .checkboxes
            .iter()
            .find(|(block, _)| *block == ix)
            .map(|(_, bounds)| *bounds)
    }

    /// The part of the window table `ix` shows its cells in. Cells scrolled
    /// out of it keep bounds outside it.
    pub fn table_view(&self, ix: usize) -> Option<Bounds<Pixels>> {
        self.0.borrow().table_view(ix)
    }

    /// Scroll a table sideways, by the least that shows the cell `at` is in,
    /// or `at` itself where the cell is wider than the table's view. Answers
    /// whether it moved.
    pub fn scroll_to_cell(&self, at: Cursor) -> bool {
        let Some(cell) = self.cell_bounds(at.block, at.part) else {
            return false;
        };
        let caret = self.position(at, Affinity::Downstream);
        let frames = self.0.borrow();
        let Some((_, scroll)) = frames.tables.iter().find(|(ix, _)| *ix == at.block) else {
            return false;
        };
        let view = scroll.bounds();
        let (left, right) = match caret {
            Some((caret, _)) if cell.size.width > view.size.width => (caret.x, caret.x),
            _ => (cell.left(), cell.right()),
        };
        let offset = scroll.offset();
        let by = if left < view.left() {
            view.left() - left
        } else if right > view.right() {
            view.right() - right
        } else {
            return false;
        };
        let x = (offset.x + by).clamp(-scroll.max_offset().x, px(0.0));
        // Cells land on device pixels, so an exact target can be missed.
        if (x - offset.x).abs() < px(0.5) {
            return false;
        }
        scroll.set_offset(point(x, offset.y));
        true
    }

    /// Where a table cell painted, padding included.
    pub fn cell_bounds(&self, ix: usize, part: Part) -> Option<Bounds<Pixels>> {
        self.0
            .borrow()
            .cells
            .iter()
            .find(|(block, at, _)| *block == ix && *at == part)
            .map(|(_, _, bounds)| *bounds)
    }

    /// The table cell under `point`: its block and part.
    pub fn cell_at(&self, point: Point<Pixels>) -> Option<(usize, Part)> {
        let frames = self.0.borrow();
        frames
            .cells
            .iter()
            .find(|(block, _, bounds)| {
                bounds.contains(&point)
                    && frames
                        .table_view(*block)
                        .is_none_or(|view| view.contains(&point))
            })
            .map(|(block, part, _)| (*block, *part))
    }

    /// Scrolls the document until the start of `range` shows, centring it
    /// when it does not.
    ///
    /// Answered over the next few frames by a document rendered with these
    /// layouts and an [`Editing::scroll`]; without one the request is dropped
    /// at the next frame. A later call replaces an earlier one.
    pub fn reveal(&self, range: Selection) {
        self.reveal_with(range, RevealMode::Center);
    }

    /// [`Self::reveal`], placing the start of `range` by `mode`.
    pub fn reveal_with(&self, range: Selection, mode: RevealMode) {
        self.0.borrow_mut().reveal = Some(Reveal {
            range,
            mode,
            tries: 0,
            scrolled: false,
            top: None,
        });
    }

    pub(super) fn revealing(&self) -> Option<Reveal> {
        self.0.borrow().reveal
    }

    pub(super) fn set_revealing(&self, reveal: Option<Reveal>) {
        self.0.borrow_mut().reveal = reveal;
    }

    pub(super) fn record(
        &self,
        block: usize,
        part: Part,
        range: Range<usize>,
        layout: TextLayout,
        shown: Shown,
    ) {
        let mut frames = self.0.borrow_mut();
        let painted = frames.texts.len();
        record_rows(
            &mut frames.rows,
            painted,
            block,
            part,
            &range,
            &layout,
            &shown,
        );
        frames.texts.push(Painted {
            block,
            part,
            range,
            layout,
            shown,
        });
    }

    pub(super) fn record_block(&self, ix: usize, bounds: Bounds<Pixels>) {
        self.0.borrow_mut().blocks.push((ix, bounds));
    }

    pub(super) fn record_language(&self, ix: usize, bounds: Bounds<Pixels>) {
        self.0.borrow_mut().languages.push((ix, bounds));
    }

    pub(super) fn record_fence(&self, ix: usize, scroll: gpui::ScrollHandle) {
        self.0.borrow_mut().fences.push((ix, scroll));
    }

    pub(super) fn record_picture(&self, ix: usize, bounds: Bounds<Pixels>) {
        self.0.borrow_mut().pictures.push((ix, bounds));
    }

    pub(super) fn record_painted(&self, ix: usize, bounds: Bounds<Pixels>) {
        self.0.borrow_mut().painted.push((ix, bounds));
    }

    pub(super) fn record_checkbox(&self, ix: usize, bounds: Bounds<Pixels>) {
        self.0.borrow_mut().checkboxes.push((ix, bounds));
    }

    pub(super) fn record_table(&self, ix: usize, scroll: gpui::ScrollHandle) {
        self.0.borrow_mut().tables.push((ix, scroll));
    }

    pub(super) fn record_cell(&self, ix: usize, part: Part, bounds: Bounds<Pixels>) {
        self.0.borrow_mut().cells.push((ix, part, bounds));
    }

    /// The height last measured for `key`, or else for whatever block was
    /// last at `ix`.
    pub(super) fn height(&self, ix: usize, key: u64) -> Option<Pixels> {
        let heights = &self.0.borrow().heights;
        heights
            .by_key
            .get(&key)
            .copied()
            .or_else(|| heights.by_index.get(ix).copied().flatten())
    }

    pub(super) fn record_height(&self, ix: usize, key: u64, height: Pixels) {
        let heights = &mut self.0.borrow_mut().heights;
        heights.by_key.insert(key, height);
        if heights.by_index.len() <= ix {
            heights.by_index.resize(ix + 1, None);
        }
        heights.by_index[ix] = Some(height);
    }

    /// A hash of each of `blocks`, hashing again only a block that is not the
    /// one hashed at its index last time.
    pub(super) fn hashes(&self, blocks: &[SharedBlock]) -> Vec<u64> {
        let held = &mut self.0.borrow_mut().hashes;
        held.truncate(blocks.len());
        blocks
            .iter()
            .enumerate()
            .map(|(ix, block)| match held.get(ix) {
                Some((was, hash)) if was.ptr_eq(block) => *hash,
                _ => {
                    let mut hasher = DefaultHasher::new();
                    block.hash(&mut hasher);
                    let hash = hasher.finish();
                    match held.get_mut(ix) {
                        Some(slot) => *slot = (block.clone(), hash),
                        None => held.push((block.clone(), hash)),
                    }
                    hash
                }
            })
            .collect()
    }

    /// Drops the heights of blocks no longer in the document once they
    /// outnumber the ones that are.
    pub(super) fn prune(&self, keys: &[u64]) {
        let heights = &mut self.0.borrow_mut().heights;
        heights.by_index.truncate(keys.len());
        if heights.by_key.len() > 2 * keys.len() {
            let keep: std::collections::HashSet<u64> = keys.iter().copied().collect();
            heights.by_key.retain(|key, _| keep.contains(key));
        }
    }

    /// Where `at` sits down the window, as last frame placed it: the top of
    /// its row where that row painted, else the top of the item holding it — a
    /// block, or a line of the source — measured or guessed. `None` before the
    /// column has been laid out.
    ///
    /// Off screen the answer is a guess until the item is built, and moves when
    /// it is measured.
    pub fn top(&self, at: Cursor) -> Option<Pixels> {
        let frames = self.0.borrow();
        let placed = frames.placed.as_ref()?;
        if let Some(row) = row_of(&frames, at, Affinity::Downstream) {
            return Some(row.bounds.top());
        }
        let item = (placed.item_of)(at);
        let top = placed.tops.get(item).or(placed.tops.last())?;
        Some(placed.origin.y + *top)
    }

    /// Record where the column put its items this frame, and whether any item
    /// moved against the column since the last one.
    pub(super) fn place(
        &self,
        origin: Point<Pixels>,
        tops: Vec<Pixels>,
        item_of: super::column::ItemOf,
    ) -> bool {
        let mut frames = self.0.borrow_mut();
        let moved = frames.placed.as_ref().is_none_or(|placed| {
            placed.tops.len() != tops.len()
                || placed
                    .tops
                    .iter()
                    .zip(&tops)
                    .any(|(was, now)| (*was - *now).abs() > px(0.5))
        });
        frames.placed = Some(Placed {
            origin,
            tops,
            item_of,
        });
        moved
    }

    pub(super) fn clear(&self) {
        let mut frames = self.0.borrow_mut();
        frames.texts.clear();
        frames.rows.clear();
        frames.blocks.clear();
        frames.languages.clear();
        frames.fences.clear();
        frames.pictures.clear();
        frames.painted.clear();
        frames.checkboxes.clear();
        frames.cells.clear();
        frames.tables.clear();
    }
}

pub(super) fn row_contains(row: &PaintedRow, offset: usize) -> bool {
    row.range.start <= offset && offset <= row.range.end
}

/// The row a caret at `at` paints on: at a soft wrap, the row before it when
/// `affinity` is upstream and the row after it otherwise.
fn row_of(frames: &Frames, at: Cursor, affinity: Affinity) -> Option<&PaintedRow> {
    let mut rows = frames
        .rows
        .iter()
        .filter(|row| row.block == at.block && row.part == at.part && row_contains(row, at.offset));
    let first = rows.next()?;
    let wrapped = first.wraps && first.range.end == at.offset;
    match (wrapped, affinity) {
        (true, Affinity::Downstream) => rows.next().or(Some(first)),
        _ => Some(first),
    }
}

/// The affinity of a caret at the end of `row`.
fn end_affinity(row: &PaintedRow) -> Affinity {
    match row.wraps {
        true => Affinity::Upstream,
        false => Affinity::Downstream,
    }
}

pub(super) fn cursor_in_row(
    frames: &Frames,
    row: &PaintedRow,
    x: Pixels,
) -> Option<(Cursor, Affinity)> {
    let painted = &frames.texts[row.painted];
    let line = painted.layout.line_layout_for_index(row.line_start)?;
    let height = row.bounds.size.height;
    let local = point(
        x - row.bounds.origin.x,
        height * (row.wrapped_row as f32 + 0.5),
    );
    let (Ok(offset) | Err(offset)) = line.closest_index_for_position(local, height);
    let offset =
        (painted.range.start + painted.shown.offset(row.line_start + offset)).min(row.range.end);
    let affinity = match offset == row.range.end {
        true => end_affinity(row),
        false => Affinity::Downstream,
    };
    Some((Cursor::new(row.block, row.part, offset), affinity))
}

pub(super) fn record_rows(
    rows: &mut Vec<PaintedRow>,
    painted: usize,
    block: usize,
    part: Part,
    range: &Range<usize>,
    layout: &TextLayout,
    shown: &Shown,
) {
    let line_height = layout.line_height();
    let bounds = layout.bounds();
    let mut origin = bounds.origin;
    let mut line_start = 0;
    for line in layout.line_layouts() {
        let shaped = &line.unwrapped_layout;
        let row_ends = line
            .wrap_boundaries()
            .iter()
            .map(|wrap| shaped.runs[wrap.run_ix].glyphs[wrap.glyph_ix].index)
            .chain([line.len()]);
        let rows_in_line = line.wrap_boundaries().len() + 1;
        let mut row_start = 0;
        for (row, row_end) in row_ends.enumerate() {
            rows.push(PaintedRow {
                painted,
                block,
                part,
                range: range.start + shown.offset(line_start + row_start)
                    ..range.start + shown.offset(line_start + row_end),
                bounds: Bounds::new(
                    origin + point(px(0.0), line_height * row as f32),
                    size(bounds.size.width, line_height),
                ),
                line_start,
                wrapped_row: row,
                wraps: row + 1 < rows_in_line,
            });
            row_start = row_end;
        }
        origin.y += line.size(line_height).height;
        line_start += line.len() + 1;
    }
}
