//! What moving a held thumb draws again: the view its bar is in, and no cached
//! view beside it.

use gpui::{
    Axis, Context, Entity, Modifiers, MouseButton, Pixels, Point, Render, ScrollHandle,
    StyleRefinement, TestAppContext, VisualTestContext, Window, div, point, prelude::*, px, size,
};
use std::{cell::Cell, rc::Rc};
use ui::{
    AppExt as _,
    list::VariableList,
    scroll::{Overlay, Visibility},
};

const SIDE: Pixels = px(200.0);

struct Beside(Rc<Cell<usize>>);

impl Render for Beside {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.0.set(self.0.get() + 1);
        div().size_full()
    }
}

enum Bar {
    Pane(Axis, ScrollHandle),
    List(VariableList<usize>),
}

impl Bar {
    fn offset(&self) -> Point<Pixels> {
        match self {
            Self::Pane(_, handle) => handle.offset(),
            Self::List(list) => list.state.scroll_px_offset_for_scrollbar(),
        }
    }
}

struct Host {
    bar: Rc<Bar>,
    beside: Entity<Beside>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let pane = div().relative().size(SIDE);
        let pane = match &*self.bar {
            Bar::Pane(axis, handle) => pane
                .child(
                    div()
                        .id("viewport")
                        .size_full()
                        .overflow_scroll()
                        .track_scroll(handle)
                        .child(div().flex_none().size(px(600.0))),
                )
                .child(Overlay::new("bar", handle, *axis)),
            Bar::List(list) => pane
                .child(list.render(|_, _, _| div().h(px(30.0)).into_any_element(), |_, _, _| {})),
        };
        div().flex().child(pane).child(
            self.beside
                .clone()
                .cached(StyleRefinement::default().size(SIDE)),
        )
    }
}

fn check(bar: Bar, from: Point<Pixels>, to: Point<Pixels>, cx: &mut TestAppContext) {
    cx.update(|cx| {
        theme::Theme::install(theme::Appearance::Light, cx);
        cx.set_scrollbar_visibility(Visibility::Always);
    });
    let (bar, drawn) = (Rc::new(bar), Rc::new(Cell::new(0)));
    let window = cx.add_window(|_, cx| Host {
        bar: bar.clone(),
        beside: cx.new(|_| Beside(drawn.clone())),
    });
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.simulate_resize(size(SIDE * 2.0, SIDE));
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let start = bar.offset();

    let left = MouseButton::Left;
    cx.simulate_mouse_move(from, None, Modifiers::default());
    cx.simulate_mouse_down(from, left, Modifiers::default());
    cx.run_until_parked();
    let before = drawn.get();
    cx.simulate_mouse_move(from + (to - from) * 0.5, left, Modifiers::default());
    cx.simulate_mouse_move(to, left, Modifiers::default());
    cx.run_until_parked();
    let held = bar.offset();
    assert_ne!(held, start, "the drag scrolled");
    assert_eq!(drawn.get(), before, "the view beside it was drawn again");
    cx.simulate_mouse_up(to, left, Modifiers::default());
    cx.simulate_mouse_move(from, None, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(bar.offset(), held, "the release ended it");
}

#[gpui::test]
fn a_vertical_drag_draws_its_own_view(cx: &mut TestAppContext) {
    let bar = Bar::Pane(Axis::Vertical, ScrollHandle::new());
    check(
        bar,
        point(px(196.0), px(20.0)),
        point(px(196.0), px(100.0)),
        cx,
    );
}

#[gpui::test]
fn a_horizontal_drag_draws_its_own_view(cx: &mut TestAppContext) {
    let bar = Bar::Pane(Axis::Horizontal, ScrollHandle::new());
    check(
        bar,
        point(px(20.0), px(196.0)),
        point(px(100.0), px(196.0)),
        cx,
    );
}

#[gpui::test]
fn a_list_drag_draws_its_own_view(cx: &mut TestAppContext) {
    let list = VariableList::default();
    list.sync((0..40).collect());
    list.scroll_to(0);
    let from = point(px(196.0), px(10.0));
    check(Bar::List(list), from, point(px(196.0), px(100.0)), cx);
}
