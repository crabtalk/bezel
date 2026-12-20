//! A disabled field: it gives up and refuses focus, no edit reaches it, and it
//! still takes the content it is set.

use gpui::{
    Context, Entity, Focusable, Render, TestAppContext, VisualTestContext, Window, div, prelude::*,
    px,
};
use theme::{Appearance, Theme};
use ui::input::{self, TextField};

struct Page(Entity<TextField>);

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(400.0)).child(self.0.clone())
    }
}

/// A focused field holding `typed`, then disabled.
fn open(typed: &str, cx: &mut TestAppContext) -> (Entity<TextField>, VisualTestContext) {
    cx.update(|cx| {
        Theme::install(Appearance::Dark, cx);
        input::init(cx);
    });
    let window = cx.add_window(|_, cx| Page(cx.new(TextField::new)));
    let page = window.root(cx).unwrap();
    let field = cx.update(|cx| page.read(cx).0.clone());
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| window.focus(&field.read(cx).focus_handle(cx), cx));
    cx.run_until_parked();
    cx.simulate_input(typed);
    cx.update(|window, cx| field.update(cx, |field, cx| field.set_disabled(true, window, cx)));
    cx.run_until_parked();
    (field, cx)
}

fn content(field: &Entity<TextField>, cx: &mut VisualTestContext) -> String {
    cx.update(|_, cx| field.read(cx).content().to_string())
}

fn focused(field: &Entity<TextField>, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| field.read(cx).focus_handle(cx).is_focused(window))
}

#[gpui::test]
fn it_gives_up_focus_and_no_edit_reaches_it(cx: &mut TestAppContext) {
    let (field, mut cx) = open("root@het", cx);
    assert!(!focused(&field, &mut cx));
    cx.simulate_input("x");
    cx.dispatch_action(input::Backspace);
    cx.dispatch_action(input::Undo);
    assert_eq!(content(&field, &mut cx), "root@het");
}

#[gpui::test]
fn a_click_does_not_focus_it(cx: &mut TestAppContext) {
    let (field, mut cx) = open("root@het", cx);
    cx.simulate_click(gpui::point(px(20.0), px(8.0)), gpui::Modifiers::none());
    assert!(!focused(&field, &mut cx));
}

#[gpui::test]
fn it_still_takes_content_set(cx: &mut TestAppContext) {
    let (field, mut cx) = open("root@het", cx);
    cx.update(|_, cx| field.update(cx, |field, cx| field.set_content("root@box", cx)));
    assert_eq!(content(&field, &mut cx), "root@box");
}
