//! Tables.

use super::*;

/// A GFM table.
///
/// Columns are content-proportional with a per-column floor: each cell is
/// shaped unwrapped to get its max-content width, and the flex resolution does
/// the rest. When even the floors no longer fit, the table scrolls sideways
/// rather than crushing every column into per-character wrapping.
#[expect(
    clippy::too_many_arguments,
    reason = "a table, its overlay, and what paints them"
)]
pub(super) fn table(
    align: &[Align],
    header: &[Text],
    rows: &[Vec<Text>],
    overlay: Overlay,
    typography: &Typography,
    theme: &Theme,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let ix = overlay.block;
    let all: Vec<&[Text]> = std::iter::once(header)
        .filter(|row| !row.is_empty())
        .chain(rows.iter().map(|row| row.as_slice()))
        .collect();
    let columns = all.iter().map(|row| row.len()).max().unwrap_or(0);
    if columns == 0 {
        return gpui::Empty.into_any_element();
    }
    let has_header = !header.is_empty();

    let text_system = window.text_system();
    let mut flats: Vec<Vec<Option<(Flat, usize)>>> = Vec::with_capacity(all.len());
    let mut content = vec![0.0f32; columns];
    for (r, row) in all.iter().enumerate() {
        let weight = if has_header && r == 0 {
            FontWeight::BOLD
        } else {
            FontWeight::NORMAL
        };
        let mut out = Vec::with_capacity(columns);
        for (c, natural) in content.iter_mut().enumerate() {
            let Some(cell) = row.get(c) else {
                out.push(None);
                continue;
            };
            let flat = flatten_with(
                cell,
                weight,
                theme,
                |name| crate::paint::marks::paint_of(cx, name, theme),
                |url| crate::app::link::preview(crate::Link::new(url, overlay.base), cx),
            );
            if !flat.text.is_empty() {
                let width = f32::from(
                    text_system
                        .shape_line(
                            flat.text.clone(),
                            px(typography.body.size()),
                            &flat.runs,
                            None,
                        )
                        .width(),
                );
                *natural = natural.max(width);
            }
            out.push(Some((flat, cell.text.len())));
        }
        flats.push(out);
    }

    let naturals: Vec<f32> = content
        .iter()
        .map(|width| (width + 2.0 * TABLE_CELL_PADDING).max(TABLE_MIN_COLUMN_WIDTH))
        .collect();
    let minimums: Vec<f32> = naturals
        .iter()
        .map(|natural| natural.min(TABLE_WRAP_COLUMN_WIDTH))
        .collect();
    let header_hint = SharedString::new_static(TABLE_HEADER_HINT);
    let hairline = theme.border;

    let mut inner = div()
        .flex()
        .flex_col()
        .w_full()
        .min_w(px(minimums.iter().sum::<f32>()));
    for (r, row) in flats.into_iter().enumerate() {
        if r > 0 {
            inner = inner.child(div().flex_none().h(px(TABLE_DIVIDER)).w_full().bg(hairline));
        }
        let mut row_el = div().flex().flex_row();
        for (c, cell) in row.into_iter().enumerate() {
            let mut cell_el = div()
                .flex_grow(naturals[c])
                .flex_shrink(naturals[c])
                .flex_basis(px(0.0))
                .min_w(px(minimums[c]))
                .p(px(TABLE_CELL_PADDING))
                .text_size(px(typography.body.size()))
                .line_height(px(typography.body.line_height()));
            cell_el = match align.get(c).copied().unwrap_or_default() {
                Align::Left => cell_el,
                Align::Center => cell_el.text_center(),
                Align::Right => cell_el.text_right(),
            };
            if let Some((flat, len)) = cell {
                // `all` drops an empty header, so a table without one starts at
                // part row 1 — row 0 is the header slot whether or not it is
                // filled.
                let row = if has_header { r } else { r + 1 };
                let part = Part::Cell { row, column: c };
                cell_el = cell_el.relative().children(overlay.layouts.map(|layouts| {
                    let layouts = layouts.clone();
                    canvas(
                        move |bounds, _, _| layouts.record_cell(ix, part, bounds),
                        |_, _, _, _| (),
                    )
                    .absolute()
                    .top(px(0.0))
                    .left(px(0.0))
                    .size_full()
                }));
                cell_el = cell_el.child(painted_text(
                    flat,
                    len,
                    typography.body.size(),
                    typography.body.line_height(),
                    Overlay {
                        // The document's placeholder is for a block, not a cell.
                        placeholder: overlay.placeholder.and((row == 0).then_some(&header_hint)),
                        ..overlay.at(part)
                    },
                    theme,
                ));
            }
            row_el = row_el.child(cell_el);
        }
        inner = inner.child(row_el);
    }

    let scroll = window
        .use_keyed_state(("md-table-scroller", ix), cx, |_, _| {
            gpui::ScrollHandle::new()
        })
        .read(cx)
        .clone();
    if let Some(layouts) = overlay.layouts {
        layouts.record_table(ix, scroll.clone());
    }
    let table = ui::scroll::Viewport::new(
        format!("md-table-scroll-{ix}"),
        div()
            .id(ElementId::named_usize("md-table", ix))
            .w_full()
            .child(inner),
        gpui::Axis::Horizontal,
    )
    .track_scroll(&scroll);
    if overlay.table_controls {
        div()
            .w_full()
            .p(px(TABLE_CONTROL_SIZE))
            .child(table)
            .into_any_element()
    } else {
        table.into_any_element()
    }
}
