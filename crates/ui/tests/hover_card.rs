use gpui::{
    Context, InteractiveText, Modifiers, StyledText, TestAppContext, VisualTestContext, Window,
    div, point, prelude::*, px, size,
};
use std::{cell::Cell, rc::Rc, time::Duration};
use ui::hover_card::HoverCard;

struct Page {
    hovered: Rc<Cell<bool>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let hovered = self.hovered.clone();
        div()
            .relative()
            .size_full()
            .child(
                div()
                    .id("background")
                    .absolute()
                    .inset_0()
                    .on_hover(move |inside, _, _| hovered.set(*inside)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(20.))
                    .left(px(20.))
                    .child(HoverCard::attach_text(
                        InteractiveText::new("trigger", StyledText::new("Preview")),
                        |_, _, _| {
                            Some(|_: &mut Window, _: &mut gpui::App| {
                                Some(
                                    div()
                                        .debug_selector(|| "hover-card-content".into())
                                        .size(px(80.))
                                        .into_any_element(),
                                )
                            })
                        },
                    )),
            )
    }
}

#[gpui::test]
fn a_hover_card_blocks_hover_on_the_page_beneath_it(cx: &mut TestAppContext) {
    let hovered = Rc::new(Cell::new(false));
    let window = cx.add_window(|_, _| Page {
        hovered: hovered.clone(),
    });
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(400.), px(300.)));

    visual.simulate_mouse_move(point(px(25.), px(25.)), None, Modifiers::none());
    visual.executor().advance_clock(Duration::from_secs(1));
    visual.run_until_parked();
    assert!(hovered.get());
    let card = visual.debug_bounds("hover-card-content").unwrap();

    visual.simulate_mouse_move(card.center(), None, Modifiers::none());
    visual.run_until_parked();
    assert!(!hovered.get());
    assert_eq!(visual.debug_bounds("hover-card-content"), Some(card));

    visual.simulate_mouse_move(point(px(300.), px(250.)), None, Modifiers::none());
    visual.run_until_parked();
    assert!(hovered.get());
}
