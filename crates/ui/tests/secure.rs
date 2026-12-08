//! A secure field: bullets on screen, the typed text in its value, and none
//! of it handed out.

use gpui::{
    ClipboardItem, Context, Entity, Focusable, Render, TestAppContext, VisualTestContext, Window,
    div, prelude::*, px,
};
use theme::{Appearance, Theme};
use ui::input::{self, BULLET, TextField};

struct Page(Entity<TextField>);

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(400.0)).child(self.0.clone())
    }
}

/// A focused secure field, painted once.
fn open(cx: &mut TestAppContext) -> (Entity<TextField>, VisualTestContext) {
    cx.update(|cx| {
        Theme::install(Appearance::Dark, cx);
        input::init(cx);
    });
    let window = cx.add_window(|_, cx| Page(cx.new(|cx| TextField::new(cx).with_secure(true))));
    let page = window.root(cx).unwrap();
    let field = cx.update(|cx| page.read(cx).0.clone());
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| window.focus(&field.read(cx).focus_handle(cx), cx));
    cx.run_until_parked();
    (field, cx)
}

fn content(field: &Entity<TextField>, cx: &mut VisualTestContext) -> String {
    cx.update(|_, cx| field.read(cx).content().to_string())
}

fn clipboard(cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()))
}

#[test]
fn the_mask_is_one_bullet_per_character() {
    // A flag and an accented `e` are one character each.
    let text = "a🇨🇳e\u{301}";
    let (shown, map) = input::masked(text);
    assert_eq!(shown, BULLET.to_string().repeat(3));
    let bullet = BULLET.len_utf8();
    assert_eq!(map.at(1), bullet, "after `a`");
    assert_eq!(map.at(9), 2 * bullet, "after the flag");
    assert_eq!(map.at(text.len()), shown.len());
    assert_eq!(map.offset(2 * bullet), 9);
    assert_eq!(map.range(&(1..9)), bullet..2 * bullet);
}

#[gpui::test]
fn the_value_is_what_was_typed(cx: &mut TestAppContext) {
    let (field, mut cx) = open(cx);
    cx.simulate_input("hunter2");
    assert_eq!(content(&field, &mut cx), "hunter2");
}

#[gpui::test]
fn copy_and_cut_hand_nothing_out(cx: &mut TestAppContext) {
    let (field, mut cx) = open(cx);
    cx.simulate_input("hunter2");
    cx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string("before".into())));
    cx.dispatch_action(input::SelectAll);
    cx.dispatch_action(input::Copy);
    assert_eq!(clipboard(&mut cx).as_deref(), Some("before"));
    cx.dispatch_action(input::Cut);
    assert_eq!(clipboard(&mut cx).as_deref(), Some("before"));
    assert_eq!(content(&field, &mut cx), "hunter2");
}

#[gpui::test]
fn paste_inserts(cx: &mut TestAppContext) {
    let (field, mut cx) = open(cx);
    cx.simulate_input("pass");
    cx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string("word".into())));
    cx.dispatch_action(input::Paste);
    assert_eq!(content(&field, &mut cx), "password");
}

#[gpui::test]
fn undo_gives_nothing_back(cx: &mut TestAppContext) {
    let (field, mut cx) = open(cx);
    cx.simulate_input("hunter2");
    cx.simulate_keystrokes("backspace");
    cx.dispatch_action(input::Undo);
    assert_eq!(content(&field, &mut cx), "hunter");

    // Edits made unmasked are not given back once the field is masked again.
    cx.update(|_, cx| field.update(cx, |field, cx| field.set_secure(false, cx)));
    cx.simulate_keystrokes("backspace");
    cx.update(|_, cx| field.update(cx, |field, cx| field.set_secure(true, cx)));
    cx.dispatch_action(input::Undo);
    assert_eq!(content(&field, &mut cx), "hunte");
}
