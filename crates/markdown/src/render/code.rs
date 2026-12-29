//! Code blocks.

use super::*;
use gpui::{Context, Task};
use ui::input::{Edit, overdraw::Layers};

/// The shaped lines of a fence, the canvas that paints the selection and the
/// annotations under them, and the one that paints the caret over them.
///
/// Highlighting recolors runs only — layout does not move, so `spans` of
/// `None` paints the same block in one plain run.
pub(super) fn code_lines(
    code: &str,
    spans: Option<Highlights>,
    overlay: Overlay,
    typography: &Typography,
    theme: &Theme,
) -> (AnyElement, AnyElement, Vec<AnyElement>) {
    let ix = overlay.block;
    // Each source line's own layout, with the slice of the code it covers —
    // the caret and a click both resolve through these. A wrapped line is
    // several rows of one layout, which is the case `range_rects` already
    // walks for a paragraph.
    let paint = RowPaint::new(&overlay, code, typography.code.size(), theme);
    let mut rows: Vec<(Range<usize>, TextLayout, Vec<TextRun>)> = Vec::new();
    let mut offset = 0usize;
    let lines: Vec<AnyElement> = code
        .split('\n')
        .map(|line| {
            let start = offset;
            offset += line.len() + 1;
            let (styled, runs) = code_line(line, start, spans.as_ref(), theme);
            rows.push((start..start + line.len(), styled.layout().clone(), runs));
            styled.into_any_element()
        })
        .collect();

    let sink = overlay.layouts.cloned();
    let over = {
        let (rows, paint) = (rows.clone(), paint.clone());
        canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                for (span, layout, runs) in &rows {
                    paint.paint_over(span, layout, runs, window);
                }
            },
        )
        .absolute()
        .size_full()
    };
    let underlay = canvas(
        |_, _, _| (),
        move |_, _, window, _| {
            for (span, layout, _) in &rows {
                if let Some(sink) = &sink {
                    sink.record(
                        ix,
                        Part::Code,
                        span.clone(),
                        layout.clone(),
                        Shown::default(),
                    );
                }
                paint.paint_under(span, layout, window);
            }
        },
    )
    .absolute()
    .size_full();

    (underlay.into_any_element(), over.into_any_element(), lines)
}

/// A highlighted byte range of a text.
pub(super) type Span = (Range<usize>, theme::HighlightKind);

/// `code`'s spans in `language`. Markdown is the one language this crate
/// colours on its own, where no highlighter does.
pub(super) fn highlight(
    highlighter: Option<crate::Highlighter>,
    language: Option<&str>,
    code: &str,
) -> Option<Vec<Span>> {
    let language = language?;
    highlighter
        .and_then(|highlighter| highlighter(language, code))
        .or_else(|| crate::source::is_markdown(language).then(|| crate::source::spans(code)))
}

/// A fence's spans, kept across frames.
///
/// Code seen for the first time is highlighted in place. An edit to it is
/// highlighted on the background executor, one job at a time, and until that
/// lands the spans from before it stand, with none over the bytes it replaced.
#[derive(Default)]
struct FenceSpans {
    code: Arc<str>,
    /// The hash of the language, code and highlighter generation last painted.
    painted: Option<u64>,
    /// The one the last highlighting was of.
    found_for: Option<u64>,
    spans: Option<Highlights>,
    job: Option<Task<()>>,
}

impl FenceSpans {
    fn paint(
        &mut self,
        language: Option<&str>,
        code: &str,
        cx: &mut Context<Self>,
    ) -> Option<Highlights> {
        let mut hasher = DefaultHasher::new();
        (language, code, crate::fence::highlight::generation(cx)).hash(&mut hasher);
        let key = hasher.finish();
        if self.painted != Some(key) {
            let edit = Edit::between(&self.code, code);
            // Fences are held by index, so one edited out of recognition is
            // another fence.
            let kept = self.code.len() - (edit.old_end - edit.start);
            if self.painted.is_none() || kept * 2 < self.code.len() {
                let highlighter = crate::fence::highlight::installed(cx);
                self.spans = highlight(highlighter, language, code).map(Highlights::from);
                self.found_for = Some(key);
                self.job = None;
            } else {
                self.spans = self.spans.as_ref().map(|spans| spans.carried(edit));
            }
            self.code = code.into();
            self.painted = Some(key);
        }
        if self.found_for != Some(key) && self.job.is_none() {
            self.job = Some(self.find(key, language, cx));
        }
        self.spans.clone()
    }

    fn find(&self, key: u64, language: Option<&str>, cx: &mut Context<Self>) -> Task<()> {
        let highlighter = crate::fence::highlight::installed(cx);
        let (language, code) = (language.map(str::to_owned), self.code.clone());
        cx.spawn(async move |held, cx| {
            let job = code.clone();
            let found = cx
                .background_executor()
                .spawn(async move { highlight(highlighter, language.as_deref(), &job) })
                .await;
            held.update(cx, |held, cx| {
                let since = Edit::between(&code, &held.code);
                held.spans = found.map(|spans| Highlights::from(spans).carried(since));
                held.found_for = Some(key);
                held.job = None;
                cx.notify();
            })
            .ok();
        })
    }
}

#[derive(Clone)]
pub(super) struct Highlights {
    pub spans: Rc<[Span]>,
    ordered: bool,
}

impl From<Vec<Span>> for Highlights {
    fn from(spans: Vec<Span>) -> Self {
        let ordered = spans.windows(2).all(|pair| {
            let (first, second) = (&pair[0].0, &pair[1].0);
            first.start <= second.start && first.end <= second.end
        });
        Self {
            spans: spans.into(),
            ordered,
        }
    }
}

impl Highlights {
    /// The spans of fence `ix`, holding `code` in `language`.
    fn fence(
        ix: usize,
        language: Option<&str>,
        code: &str,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Self> {
        window
            .use_keyed_state(("md-fence-spans", ix), cx, |_, _| FenceSpans::default())
            .update(cx, |held, cx| held.paint(language, code, cx))
    }

    /// These spans in the text `edit` leaves, with none over what it put in.
    pub(super) fn carried(&self, edit: Edit) -> Self {
        let shift = |at: usize| at - edit.old_end + edit.new_end;
        let mut kept = Vec::with_capacity(self.spans.len());
        for (range, kind) in self.spans.iter() {
            if range.start < edit.start {
                kept.push((range.start..range.end.min(edit.start), *kind));
            }
            if range.end > edit.old_end {
                kept.push((
                    shift(range.start.max(edit.old_end))..shift(range.end),
                    *kind,
                ));
            }
        }
        kept.into()
    }

    fn within(&self, start: usize, end: usize) -> impl Iterator<Item = &Span> {
        let spans = if self.ordered {
            let first = self.spans.partition_point(|(range, _)| range.end <= start);
            let rest = &self.spans[first..];
            &rest[..rest.partition_point(|(range, _)| range.start < end)]
        } else {
            &self.spans
        };
        spans
            .iter()
            .filter(move |(range, _)| range.end > start && range.start < end)
    }
}

/// One line of code, coloured by the spans over the text it came from, and
/// its runs.
///
/// Runs are measured within the line; spans are byte ranges over the whole
/// text, so every span is clipped to the line and rebased.
pub(super) fn code_line(
    line: &str,
    start: usize,
    spans: Option<&Highlights>,
    theme: &Theme,
) -> (StyledText, Vec<TextRun>) {
    let mono = font(theme.font_mono.clone());
    let run = |len: usize, color: Hsla| TextRun {
        len,
        font: mono.clone(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let mut runs = Vec::new();
    let mut pos = 0usize;
    if let Some(spans) = spans {
        let end = start + line.len();
        for (range, kind) in spans.within(start, end) {
            let s = range.start.clamp(start, end) - start;
            let e = range.end.min(end) - start;
            if s > pos {
                runs.push(run(s - pos, theme.text));
            }
            runs.push(run(e - s, theme.syntax.color(*kind)));
            pos = e;
        }
    }
    if pos < line.len() {
        runs.push(run(line.len() - pos, theme.text));
    }
    if runs.is_empty() {
        runs.push(run(0, theme.text));
    }
    let styled = StyledText::new(SharedString::from(line.to_string())).with_runs(runs.clone());
    (styled, runs)
}

/// What paints with a line of code: the selection and the annotations under
/// it, the caret and the text they leave unreadable over it, each clipped to the slice of the text the line
/// covers.
#[derive(Clone)]
pub(super) struct RowPaint {
    caret: Option<usize>,
    /// The grapheme after the caret, over the whole text.
    glyph: Option<Range<usize>>,
    affinity: Affinity,
    shape: ui::input::CaretShape,
    height: ui::input::CaretHeight,
    hollow: bool,
    font: SharedString,
    /// What is painted under the code, over the whole text.
    layers: Layers<()>,
    caret_color: Hsla,
    /// What the code is painted on.
    page: Hsla,
    code_size: f32,
}

impl RowPaint {
    /// The same paint, its caret hollow or not.
    pub(super) fn hollow(&self, hollow: bool) -> Self {
        Self {
            hollow,
            ..self.clone()
        }
    }

    pub(super) fn new(overlay: &Overlay, code: &str, code_size: f32, theme: &Theme) -> Self {
        let caret = overlay.caret_painted();
        Self {
            caret,
            glyph: caret.and_then(|offset| overlay.covered(code, offset)),
            affinity: overlay.affinity(),
            shape: overlay.caret_shape,
            height: overlay.caret_height,
            hollow: overlay.caret_hollow(),
            font: theme.font_mono.clone(),
            layers: {
                let mut layers = Layers::new();
                for (range, color) in overlay.annotated(code.len(), theme) {
                    layers = layers.wash(range, color, ());
                }
                if let Some(range) = overlay.selected(code.len()) {
                    layers = layers.select(range, theme.selection, ());
                }
                layers
            },
            caret_color: theme.caret,
            page: theme.bg,
            code_size,
        }
    }

    /// The grapheme a solid block covers.
    fn cut(&self) -> Option<&Range<usize>> {
        self.glyph
            .as_ref()
            .filter(|_| self.shape.cuts_out(self.hollow))
    }

    pub(super) fn paint_under(
        &self,
        span: &Range<usize>,
        layout: &TextLayout,
        window: &mut Window,
    ) {
        for (range, color, ()) in self.layers.clipped(span).painted() {
            for rect in range_rects(layout, range, 0.0, 0.0) {
                window.paint_quad(quad(
                    rect,
                    px(2.0),
                    color,
                    px(0.0),
                    gpui::transparent_black(),
                    BorderStyle::default(),
                ));
            }
        }
    }

    /// `runs` are the line's, `span` its slice of the whole text.
    pub(super) fn paint_over(
        &self,
        span: &Range<usize>,
        layout: &TextLayout,
        runs: &[TextRun],
        window: &mut Window,
    ) {
        let layers = self.layers.clipped(span);
        ui::input::overdraw::paint(
            layout.line_layouts().iter().map(|line| &**line),
            layout.bounds().origin,
            layout.line_height(),
            px(2.0),
            &ui::input::overdraw::overdraws(runs, self.page, &layers),
            window,
        );
        if let Some(offset) = self.caret.filter(|at| span.contains(at) || *at == span.end) {
            let glyph = self
                .cut()
                .map(|glyph| glyph.start - span.start..glyph.end - span.start);
            paint_caret(
                layout,
                offset - span.start,
                self.affinity,
                glyph.as_ref(),
                CaretPaint {
                    shape: self.shape,
                    height: self.height,
                    hollow: self.hollow,
                    color: self.caret_color,
                    cover: ui::input::caret::cover(
                        runs,
                        offset - span.start,
                        self.page,
                        &layers,
                        self.caret_color,
                    ),
                    size: self.code_size,
                    face: font(self.font.clone()),
                },
                window,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn code_block(
    language: Option<&str>,
    code: &str,
    note: Option<SharedString>,
    overlay: Overlay,
    typography: &Typography,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let ix = overlay.block;
    let spans = Highlights::fence(ix, language, code, window, cx);
    let (underlay, over, lines) = code_lines(code, spans, overlay, typography, theme);
    let wrap = cx.markdown_layout().wrap_code;
    let scroll = (!wrap).then(|| {
        let scroll = window
            .use_keyed_state(("md-code-scroller", ix), cx, |_, _| {
                gpui::ScrollHandle::new()
            })
            .read(cx)
            .clone();
        if let Some(layouts) = overlay.layouts {
            layouts.record_fence(ix, scroll.clone());
        }
        scroll
    });
    let body = code_body(ix, underlay, over, lines, typography, scroll.as_ref());

    fence_panel(theme)
        // The band is unconditional: it is where the copy button already floats,
        // and where a host puts its language control — which needs somewhere to
        // sit on a block that has no language yet.
        .child(
            fence_band(theme)
                .text_color(match language {
                    Some(_) => theme.text_muted,
                    None => theme.text_faint,
                })
                // The label's own box, not the band's: a host hanging a picker
                // here wants it around the word, and only the word knows how
                // wide the word is.
                .child(
                    div()
                        .relative()
                        .children(overlay.layouts.map(|layouts| {
                            let layouts = layouts.clone();
                            canvas(
                                move |bounds, _, _| layouts.record_language(ix, bounds),
                                |_, _, _, _| (),
                            )
                            .absolute()
                            .size_full()
                        }))
                        .child(SharedString::from(
                            language.unwrap_or(PLAIN_LANGUAGE).to_string(),
                        )),
                ),
        )
        .child(body)
        .children(note.map(|note| fence_note(note, ix, window, cx)))
        .children(
            (overlay.copy == CopyButton::Shown).then(|| copy_button(code, ix, theme, window, cx)),
        )
        .into_any_element()
}

/// The lines of a fence: wrapped to the block, or scrolling sideways under
/// `scroll`.
pub(super) fn code_body(
    ix: usize,
    underlay: AnyElement,
    over: AnyElement,
    lines: Vec<AnyElement>,
    typography: &Typography,
    scroll: Option<&gpui::ScrollHandle>,
) -> AnyElement {
    let column = div()
        .flex()
        .flex_col()
        .px(px(CODE_PADDING_X))
        .children(lines);
    let body = div()
        .id(ElementId::named_usize("md-code", ix))
        .relative()
        .py(px(CODE_PADDING_Y))
        .text_size(px(typography.code.size()))
        .line_height(px(typography.code.line_height()))
        .child(underlay);
    let Some(scroll) = scroll else {
        // The column is the block's width here rather than its widest line's,
        // which is what gives the text something to wrap against.
        return body.child(column.w_full()).child(over).into_any_element();
    };
    ui::scroll::Viewport::new(
        format!("md-code-scroll-{ix}"),
        body.flex()
            .flex_row()
            .whitespace_nowrap()
            // The padding belongs to the lines, not to the scroller: a scroll
            // container's trailing padding is not part of what it will scroll
            // to, so the last characters of a long line sit behind the right
            // edge with nowhere left to go. As a row's only item this column is
            // sized by its widest line, and the padding rides along inside that
            // width.
            .child(column.items_start())
            .child(over),
        gpui::Axis::Horizontal,
    )
    .track_scroll(scroll)
    .into_any_element()
}

#[cfg(test)]
#[path = "../../tests/unit/highlights.rs"]
mod tests;
