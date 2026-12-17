//! Sideways: one owner for the horizontal wheel over a surface whose two axes
//! scroll in different elements.

use super::*;

use std::cell::RefCell;

use gpui::{DispatchPhase, HitboxBehavior, OngoingScroll, ScrollEvent};

/// The gesture a [`take_sideways`] surface is in the middle of, kept by the
/// view across frames.
#[derive(Clone, Default)]
pub struct SidewaysState(Rc<RefCell<OngoingScroll>>);

/// Move `handle` sideways by the wheel over the element this is laid over, and
/// let the wheel through to what is under it only when it goes up or down.
///
/// gpui locks a gesture to one axis within one scrolling `div`; `gpui::list`
/// takes every vertical delta it is given. A surface whose rows are a list and
/// whose columns scroll sideways in other elements moves both on a diagonal
/// gesture, unless one listener decides the axis first. This is that listener:
/// a trackpad gesture is locked to its dominant axis as a `div` locks it, and a
/// sideways one moves `handle` and goes no further. A mouse wheel goes sideways
/// only where it turns more sideways than down (Shift on macOS).
///
/// `handle` must have no other writer: the elements that track it clip rather
/// than scroll (`overflow_x_hidden`), or their own lock moves it too.
///
/// Laid over the surface, absolute and filling it, before the surface's
/// content.
pub fn take_sideways(handle: &ScrollHandle, state: &SidewaysState) -> impl IntoElement {
    let handle = handle.clone();
    let gesture = state.0.clone();
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            let view = window.current_view();
            window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || !hitbox.should_handle_scroll(window) {
                    return;
                }
                let raw = event.delta.pixel_delta(window.line_height());
                let mut delta = raw;
                if event.delta.precise() {
                    gesture.borrow_mut().filter(&mut delta, event.touch_phase);
                } else if delta.x.abs() <= delta.y.abs() {
                    return;
                }
                let sideways = delta.x.abs() > delta.y.abs();
                let filtered_out = delta == Point::default() && raw != Point::default();
                if !sideways && !filtered_out {
                    return;
                }
                let offset = handle.offset();
                let next = point(
                    (offset.x + delta.x).clamp(-handle.max_offset().x.max(px(0.0)), px(0.0)),
                    offset.y,
                );
                if next != offset {
                    handle.set_offset(next);
                    cx.notify(view);
                }
                cx.stop_propagation();
            });
        },
    )
    .absolute()
    .inset_0()
}
