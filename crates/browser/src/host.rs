use gpui::{
    AnyElement, App, Bounds, Corners, CursorStyle, Element, ElementId, FocusHandle,
    GlobalElementId, Hitbox, HitboxBehavior, InspectorElementId, LayoutId, Pixels, RenderImage,
    Style, Window, relative,
};
use std::{
    cell::Cell,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};
use ui::cover::{self, Mark};

/// A native surface placed or composited by a [`Host`].
pub(crate) trait Surface: 'static {
    const COMPOSITED: bool = false;
    fn accepts_input(&self) -> bool {
        true
    }
    fn paint(
        _this: &Rc<Self>,
        _bounds: Bounds<Pixels>,
        _hitbox: &Hitbox,
        _owner: u64,
        _window: &mut Window,
        _cx: &mut App,
    ) {
    }
    /// What a composited surface is laid out and painted as, in the host's
    /// place; the host takes no mouse input or focus of its own then.
    fn element(_this: &Rc<Self>, _window: &mut Window, _cx: &mut App) -> Option<AnyElement> {
        None
    }
    fn focus(&self) -> Option<&FocusHandle>;
    /// The token of the [`Shown`] that placed the surface last.
    fn owner(&self) -> &Cell<u64>;
    fn place(this: &Rc<Self>, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App);
    fn park(&self);
    /// Called in place of [`Surface::place`] in a frame where something is
    /// painted over the surface.
    fn cover(&self);
    /// What to paint in the surface's place while it is covered.
    fn still(&self) -> Option<Arc<RenderImage>>;
    /// A still no longer painted, once the surface is uncovered.
    fn take_dropped(&self) -> Option<Arc<RenderImage>>;
}

/// Fills its parent and places a surface over itself.
pub(crate) struct Host<S: Surface> {
    pub(crate) surface: Rc<S>,
}

impl<S: Surface> Element for Host<S> {
    type RequestLayoutState = Option<AnyElement>;
    type PrepaintState = (Hitbox, Mark);

    fn id(&self) -> Option<ElementId> {
        Some("webview".into())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Option<AnyElement>) {
        if let Some(mut element) = S::element(&self.surface, window, cx) {
            return (element.request_layout(window, cx), Some(element));
        }
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, [], cx), None)
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        element: &mut Option<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) -> (Hitbox, Mark) {
        let takes_input = element.is_none() && self.surface.accepts_input();
        if takes_input && let Some(focus) = self.surface.focus() {
            window.set_focus_handle(focus, cx);
        }
        // A gpui drag is released on whatever is under the page: a blocking
        // hitbox leaves every drop target behind it un-hovered.
        let hitbox = window.insert_hitbox(
            bounds,
            if takes_input && !cx.has_active_drag() {
                HitboxBehavior::BlockMouse
            } else {
                HitboxBehavior::Normal
            },
        );
        if let Some(element) = element {
            element.prepaint(window, cx);
        }
        (hitbox, cover::mark())
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        element: &mut Option<AnyElement>,
        (hitbox, mark): &mut (Hitbox, Mark),
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(element) = element {
            element.paint(window, cx);
        } else if self.surface.accepts_input() {
            // gpui's view tracks the pointer across the page's pixels too, and
            // resets the platform cursor whenever its own style under the
            // pointer changes, over whatever the page set.
            window.set_cursor_style(CursorStyle::Arrow, hitbox);
        }
        let Some(id) = id else { return };
        let covered = !S::COMPOSITED && cover::covered(*mark, bounds, window, cx);
        let surface = self.surface.clone();
        window.with_element_state::<Shown<S>, _>(id, |shown, window| {
            let shown = shown.unwrap_or_else(|| Shown::new(surface.clone()));
            surface.owner().set(shown.token);
            if S::COMPOSITED {
                S::paint(&surface, bounds, hitbox, shown.token, window, cx);
            } else {
                if covered {
                    surface.cover();
                } else {
                    S::place(&surface, bounds, window, cx);
                }
            }
            ((), shown)
        });
        if S::COMPOSITED {
            return;
        }
        if let Some(still) = self.surface.take_dropped() {
            let _ = window.drop_image(still);
        }
        if let Some(still) = self.surface.still() {
            let _ = window.paint_image(bounds, bounds, Corners::default(), still, 0, false);
        }
    }
}

/// Held in the host's element state. gpui drops the state of an element a
/// frame did not paint, which is what parks the surface.
struct Shown<S: Surface> {
    surface: Rc<S>,
    token: u64,
}

impl<S: Surface> Shown<S> {
    fn new(surface: Rc<S>) -> Self {
        static TOKENS: AtomicU64 = AtomicU64::new(1);
        Self {
            surface,
            token: TOKENS.fetch_add(1, Ordering::Relaxed),
        }
    }
}

impl<S: Surface> Drop for Shown<S> {
    // A host whose id path changed paints its new state before the old one is
    // dropped, so only the state that placed the surface last may park it.
    fn drop(&mut self) {
        if self.surface.owner().get() == self.token {
            self.surface.park();
        }
    }
}
