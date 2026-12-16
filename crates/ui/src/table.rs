//! Table — for rows that are *tuples*.
//!
//! Most lists of things in this library are records, and a record reads better
//! as a card: [`group_box`](crate::widgets::Scaffolding::group_box) + `card_row` + `row_title` +
//! `meta_line` already does that, and does it better than a table would. Reach
//! for this one only when the third column of every row has to line up, because
//! reading *down* it is the point.
//!
//! Which is also the failure this component exists to prevent. A header and a
//! body that size their own cells drift apart the moment either changes, and
//! nothing catches it — both halves look right on their own. So the columns are
//! declared once and shared:
//!
//! ```ignore
//! const COLUMNS: &[Column] = ..;                     // one declaration
//!
//! table(&theme)
//!     .child(header(&theme).children(COLUMNS.iter().enumerate().map(|(index, column)| {
//!         header_cell(&theme, column, sorted_direction(index))
//!             .id(("column", index))
//!             .on_click(cx.listener(move |view, _, _, cx| view.sort_by(index, cx)))
//!     })))
//!     .children(rows.iter().enumerate().map(|(index, item)| {
//!         row(&theme, COLUMNS, index == 0, false, vec![
//!             item.name.clone().into_any_element(),
//!             item.kind.clone().into_any_element(),
//!         ])
//!     }))
//! ```
//!
//! Sorting is the caller's: [`next_sort`] says what a click on a heading means,
//! the caller sorts its own rows, and this module paints the arrow. Nothing here
//! holds data, so nothing here can hold it out of date.

use gpui::{AnyElement, Pixels, SharedString, div, prelude::*, px, relative};

use theme::{Selection, TextStyle, Theme, Typeset, ink};

use crate::icons;

/// How wide a column is: a fixed measure, or a share of what is left after the
/// fixed ones have taken theirs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Width {
    Fixed(Pixels),
    Flex(f32),
}

/// Which edge a cell's content sits against.
///
/// There is no `Center`, deliberately: in a column of data it is almost always
/// the wrong answer, and offering it is how tables end up with one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Start,
    End,
}

/// One column, declared once and handed to both the header and every row.
#[derive(Clone, Debug)]
pub struct Column {
    pub label: SharedString,
    pub width: Width,
    pub align: Align,
    /// The mark the header draws before the label: what the column holds.
    pub icon: Option<icons::Icon>,
}

impl Column {
    pub fn new(label: impl Into<SharedString>, width: Width) -> Self {
        Self {
            label: label.into(),
            width,
            align: Align::Start,
            icon: None,
        }
    }

    /// Draw `icon` before the header's label.
    pub fn with_icon(mut self, icon: impl Into<icons::Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Right-align this column — what a number wants, so its digits line up by
    /// place value rather than by however wide the last one was.
    pub fn align_end(mut self) -> Self {
        self.align = Align::End;
        self
    }
}

/// Which column a table is sorted by, and which way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sort {
    pub column: usize,
    pub ascending: bool,
}

/// What a click on `column`'s heading means: the sorted column reverses, any
/// other column starts ascending.
///
/// Starting fresh rather than inheriting the previous column's direction is the
/// part worth being deliberate about — carrying it over means clicking a new
/// heading can sort it descending, which reads as the table ignoring the click.
pub fn next_sort(current: Option<Sort>, column: usize) -> Sort {
    match current {
        Some(sort) if sort.column == column => Sort {
            column,
            ascending: !sort.ascending,
        },
        _ => Sort {
            column,
            ascending: true,
        },
    }
}

/// Horizontal padding on every cell, header and body alike — the one number
/// that has to agree for columns to line up.
pub const CELL_X: f32 = 12.0;
/// Vertical padding on every body cell.
pub const CELL_Y: f32 = 9.0;

/// The frame. Clipped, so a row's hover wash cannot square off the corners.
pub fn table(theme: &Theme) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .w_full()
        .rounded(px(Theme::panel_radius()))
        .border_1()
        .border_color(theme.border)
        .overflow_hidden()
}

/// The heading strip. Fill [`header_cell`]s into it, one per column.
pub fn header(theme: &Theme) -> gpui::Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .w_full()
        .bg(ink(0.03))
        .border_b_1()
        .border_color(theme.border)
}

/// One heading. `sorted` carries the direction when this is the sorted column,
/// and `None` when it is not.
///
/// Returns a plain `Div` like the rest of this crate: a table that does not sort
/// simply never adds the `.id`/`.on_click` that would make it.
pub fn header_cell(theme: &Theme, column: &Column, sorted: Option<bool>) -> gpui::Div {
    cell_frame(column)
        .truncate()
        .py(px(8.0))
        .gap(px(4.0))
        .text_style(TextStyle::Subheadline)
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(if sorted.is_some() {
            theme.text
        } else {
            theme.text_muted
        })
        .cursor_pointer()
        .when_some(column.icon.clone(), |cell, icon| {
            cell.child(
                icons::icon(icon)
                    .size(px(12.0))
                    .flex_none()
                    .text_color(theme.text_faint),
            )
        })
        .child(div().min_w_0().child(column.label.clone()))
        .when_some(sorted, |cell, ascending| {
            cell.child(
                icons::icon(if ascending {
                    icons::glyph::ArrowUp
                } else {
                    icons::glyph::ArrowDown
                })
                .size(px(11.0))
                .flex_none()
                .text_color(theme.text_muted),
            )
        })
}

/// One body row, its cells zipped onto the columns.
///
/// With no selection fill, the row installs a hover background. Do not chain
/// `.hover(...)` on it: gpui permits only one hover style per element.
/// `cells` must have one entry per column; debug builds assert this.
pub fn row(
    theme: &Theme,
    columns: &[Column],
    first: bool,
    selected: Selection,
    cells: Vec<AnyElement>,
) -> gpui::Div {
    row_with_wrapping(theme, columns, first, selected, cells, |_| false)
}

pub fn row_with_wrapping(
    theme: &Theme,
    columns: &[Column],
    first: bool,
    selected: Selection,
    cells: Vec<AnyElement>,
    wraps: impl Fn(&Column) -> bool,
) -> gpui::Div {
    let row = div();
    let row = if let Some(fill) = selected.fill(theme) {
        row.bg(fill)
    } else {
        // The same wash `card_row` uses, so a table and a card list read as one
        // system rather than two.
        row.hover(|s| s.bg(theme.element_hover))
    };
    body_row(row, theme, columns, first, cells, wraps)
}

/// One body row of a sheet: [`row_with_wrapping`] with no fill and no hover
/// wash.
pub fn sheet_row(
    theme: &Theme,
    columns: &[Column],
    first: bool,
    cells: Vec<AnyElement>,
    wraps: impl Fn(&Column) -> bool,
) -> gpui::Div {
    body_row(div(), theme, columns, first, cells, wraps)
}

fn body_row(
    row: gpui::Div,
    theme: &Theme,
    columns: &[Column],
    first: bool,
    cells: Vec<AnyElement>,
    wraps: impl Fn(&Column) -> bool,
) -> gpui::Div {
    debug_assert_eq!(
        cells.len(),
        columns.len(),
        "a table row must have one cell per column"
    );
    row.flex()
        .flex_row()
        .items_center()
        .w_full()
        .when(!first, |row| {
            row.border_t_1().border_color(theme.border.opacity(0.6))
        })
        .text_style(TextStyle::Callout)
        .text_color(theme.text)
        .children(columns.iter().zip(cells).map(|(column, content)| {
            let wrap = wraps(column);
            cell_frame(column)
                .when(wrap, |cell| cell.overflow_hidden().whitespace_normal())
                .when(!wrap, |cell| cell.truncate())
                .py(px(CELL_Y))
                .child(
                    div()
                        .min_w_0()
                        .w_full()
                        .when(column.align == Align::End, |cell| cell.text_right())
                        .child(content),
                )
        }))
}

/// One cell of a sheet's index: a column's letter over it, or a row's number
/// beside it. `selected` while the selection reaches its column or row.
pub fn index_cell(theme: &Theme, label: impl Into<SharedString>, selected: bool) -> gpui::Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .bg(if selected {
            theme.accent.opacity(0.14)
        } else {
            ink(0.03)
        })
        .text_style(TextStyle::Caption)
        .text_color(if selected {
            theme.accent
        } else {
            theme.text_faint
        })
        .child(label.into())
}

fn cell_frame(column: &Column) -> gpui::Div {
    let cell = div()
        .flex()
        .flex_row()
        .items_center()
        .min_w_0()
        .px(px(CELL_X))
        .when(column.align == Align::End, |cell| cell.justify_end());
    match column.width {
        Width::Fixed(width) => cell.flex_none().w(width),
        // A zero basis, so the share is of the whole remaining space rather than
        // of whatever the content happens to measure.
        Width::Flex(weight) => cell
            .flex_grow(weight)
            .flex_shrink(1.0)
            .flex_basis(relative(0.0)),
    }
}
