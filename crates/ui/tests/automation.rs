//! A window's controls read and acted on by name, through its accessibility
//! tree.

use gpui::{
    AccessibleAction, Context, Entity, FocusHandle, Render, Role, TestAppContext, Toggled,
    VisualTestContext, Window, accesskit::ActionData, div, prelude::*, px, size,
};
use theme::{Appearance, Theme};
use ui::{
    automation::{self, Error, ProblemKind, Snapshot},
    focus,
    input::{self, TextField},
    tabs,
    widgets::{Button, Controls as _},
};

struct Page {
    root: FocusHandle,
    field: Entity<TextField>,
    saves: usize,
    tab: &'static str,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::of(cx);
        let tab = |key: &'static str, page: &Page| {
            let state = if page.tab == key {
                tabs::State::Front
            } else {
                tabs::State::Resting
            };
            tabs::tab(theme, key, tabs::Label::new(key), state).on_click(cx.listener(
                move |page, _, _, cx| {
                    page.tab = key;
                    cx.notify();
                },
            ))
        };
        div()
            .track_focus(&self.root)
            .size_full()
            .flex()
            .flex_col()
            .child(
                tabs::bar("sections")
                    .child(tab("General", self))
                    .child(tab("Members", self)),
            )
            .child(self.field.clone())
            .child(
                Button::new("save", "Save").on_press(cx.listener(|page, _, _, cx| {
                    page.saves += 1;
                    cx.notify();
                })),
            )
            .child(Button::new("remove-a", "Remove"))
            .child(Button::new("remove-b", "Remove"))
    }
}

/// Every rule `Snapshot::problems` checks, broken once, beside a switch row
/// built the way the docs ask.
struct Broken;

impl Render for Broken {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::of(cx);
        let front =
            |key: &'static str| tabs::tab(theme, key, tabs::Label::new(key), tabs::State::Front);
        div()
            .child(
                tabs::bar("two-in-front")
                    .child(front("A"))
                    .child(front("B")),
            )
            .child(tabs::bar("empty"))
            .child(front("Loose"))
            .child(
                div()
                    .id("unnamed")
                    .role(Role::Button)
                    .on_click(|_, _, _| {}),
            )
            .child(div().id("untoggled").role(Role::Switch).aria_label("Wi-Fi"))
            .child(
                div()
                    .id("toggled")
                    .role(Role::Switch)
                    .aria_label("Bluetooth")
                    .aria_toggled(Toggled::True)
                    .on_click(|_, _, _| {})
                    .child(theme.toggle(true)),
            )
    }
}

fn open(cx: &mut TestAppContext) -> (Entity<Page>, VisualTestContext) {
    show(cx, |cx| Page {
        root: cx.focus_handle(),
        field: cx.new(|cx| TextField::new(cx).with_label("Project name")),
        saves: 0,
        tab: "General",
    })
}

fn show<V: Render>(
    cx: &mut TestAppContext,
    view: impl FnOnce(&mut Context<V>) -> V,
) -> (Entity<V>, VisualTestContext) {
    cx.update(|cx| {
        Theme::install(Appearance::Dark, cx);
        focus::init(cx);
        input::init(cx);
    });
    let window = cx.add_window(|_, cx| view(cx));
    let page = window.root(cx).unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(400.0), px(300.0)));
    visual.update(|window, _| window.request_a11y_tree(true));
    visual.run_until_parked();
    (page, visual)
}

#[gpui::test]
fn a_snapshot_lists_each_control_with_its_role_name_and_state(cx: &mut TestAppContext) {
    let (_, mut cx) = open(cx);
    let snapshot = cx.update(|window, _| Snapshot::of(window));
    let general = snapshot.named("General").unwrap();
    assert_eq!(general.role, Role::Tab);
    assert_eq!(general.selected, Some(true));
    assert!(general.actions.contains(&AccessibleAction::Click));
    assert_eq!(snapshot.named("Members").unwrap().selected, Some(false));
    let field = snapshot.named("Project name").unwrap();
    assert_eq!(field.role, Role::TextInput);
    assert_eq!(field.value.as_deref(), Some(""));
    assert!(field.actions.contains(&AccessibleAction::SetValue));
    assert_eq!(snapshot.named("Save").unwrap().role, Role::Button);
    assert!(
        snapshot
            .controls
            .iter()
            .any(|control| control.role == Role::TabList)
    );
}

#[gpui::test]
fn a_page_built_from_bezel_components_has_no_problems(cx: &mut TestAppContext) {
    let (_, mut cx) = open(cx);
    let snapshot = cx.update(|window, _| Snapshot::of(window));
    assert_eq!(snapshot.problems(), Vec::new());
}

#[gpui::test]
fn problems_name_each_control_an_agent_cannot_find_or_read(cx: &mut TestAppContext) {
    let (_, mut cx) = show(cx, |_| Broken);
    let snapshot = cx.update(|window, _| Snapshot::of(window));
    let problems: Vec<_> = snapshot
        .problems()
        .into_iter()
        .map(|problem| (problem.kind, problem.control.name))
        .collect();
    assert_eq!(
        problems,
        [
            (ProblemKind::SelectedTabs(2), None),
            (ProblemKind::EmptyTabList, None),
            (ProblemKind::TabOutsideList, Some("Loose".to_owned())),
            (ProblemKind::Unnamed, None),
            (ProblemKind::Untoggled, Some("Wi-Fi".to_owned())),
        ]
    );
}

#[gpui::test]
fn acting_by_name_clicks_and_sets_values(cx: &mut TestAppContext) {
    let (page, mut cx) = open(cx);
    cx.update(|window, cx| {
        automation::act(window, cx, "Save", AccessibleAction::Click, None).unwrap();
        automation::act(window, cx, "Members", AccessibleAction::Click, None).unwrap();
        automation::act(
            window,
            cx,
            "Project name",
            AccessibleAction::SetValue,
            Some(ActionData::Value("Atlas".into())),
        )
        .unwrap();
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        let page = page.read(cx);
        assert_eq!(page.saves, 1);
        assert_eq!(page.tab, "Members");
        assert_eq!(page.field.read(cx).content().as_ref(), "Atlas");
    });
    let snapshot = cx.update(|window, _| Snapshot::of(window));
    assert_eq!(snapshot.named("Members").unwrap().selected, Some(true));
    assert_eq!(
        snapshot.named("Project name").unwrap().value.as_deref(),
        Some("Atlas")
    );
}

#[gpui::test]
fn a_missing_shared_or_unsupported_name_acts_on_nothing(cx: &mut TestAppContext) {
    let (page, mut cx) = open(cx);
    cx.update(|window, cx| {
        assert!(matches!(
            automation::act(window, cx, "Delete", AccessibleAction::Click, None),
            Err(Error::Missing(_))
        ));
        assert!(matches!(
            automation::act(window, cx, "Remove", AccessibleAction::Click, None),
            Err(Error::Ambiguous { matches, .. }) if matches.len() == 2
        ));
        assert!(matches!(
            automation::act(window, cx, "Save", AccessibleAction::SetValue, None),
            Err(Error::Unsupported { .. })
        ));
    });
    cx.run_until_parked();
    cx.update(|_, cx| assert_eq!(page.read(cx).saves, 0));
}
